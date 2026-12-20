//! PostgreSQL backend for the [`Database`] API.

use std::ops::{Deref, DerefMut};
use std::sync::{Condvar, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

use postgres::{Client, NoTls, Row};

use crate::db::{AuditEntry, Database, Member, SecretMetadata, User};

/// Tokens expire after this long (seconds) without use, matching redb.
const TOKEN_LIFETIME: i64 = 30 * 24 * 60 * 60;

/// One last-used update per hour instead of one per request.
const TOKEN_TOUCH_INTERVAL: i64 = 60 * 60;

const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS users (
    id BIGSERIAL PRIMARY KEY,
    email TEXT NOT NULL UNIQUE,
    password_hash TEXT NOT NULL,
    role TEXT NOT NULL DEFAULT 'user',
    created_at BIGINT NOT NULL
);
CREATE TABLE IF NOT EXISTS identities (
    user_id BIGINT PRIMARY KEY REFERENCES users(id),
    public_key BYTEA NOT NULL,
    fingerprint TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS api_tokens (
    token_hash TEXT PRIMARY KEY,
    user_id BIGINT NOT NULL REFERENCES users(id),
    created_at BIGINT NOT NULL,
    last_used_at BIGINT
);
ALTER TABLE api_tokens ADD COLUMN IF NOT EXISTS last_used_at BIGINT;
CREATE TABLE IF NOT EXISTS teams (
    id BIGSERIAL PRIMARY KEY,
    name TEXT NOT NULL UNIQUE,
    created_at BIGINT NOT NULL
);
CREATE TABLE IF NOT EXISTS team_members (
    team_id BIGINT NOT NULL REFERENCES teams(id),
    user_id BIGINT NOT NULL REFERENCES users(id),
    role TEXT NOT NULL,
    PRIMARY KEY (team_id, user_id)
);
CREATE TABLE IF NOT EXISTS wrapped_keys (
    owner TEXT NOT NULL,
    user_id BIGINT NOT NULL REFERENCES users(id),
    key_type TEXT NOT NULL,
    ciphertext BYTEA NOT NULL,
    PRIMARY KEY (owner, user_id, key_type)
);
CREATE TABLE IF NOT EXISTS secrets (
    id BIGSERIAL PRIMARY KEY,
    owner TEXT NOT NULL,
    store TEXT NOT NULL DEFAULT 'generic',
    kind TEXT NOT NULL DEFAULT 'generic',
    name TEXT NOT NULL,
    version BIGINT NOT NULL DEFAULT 1,
    content_type TEXT NOT NULL DEFAULT 'application/octet-stream',
    blob_key TEXT NOT NULL,
    created_at BIGINT NOT NULL,
    updated_at BIGINT NOT NULL,
    UNIQUE (owner, name)
);
CREATE TABLE IF NOT EXISTS login_attempts (
    key TEXT PRIMARY KEY,
    count BIGINT NOT NULL,
    started_at BIGINT NOT NULL
);
CREATE TABLE IF NOT EXISTS audit (
    id BIGSERIAL PRIMARY KEY,
    actor TEXT NOT NULL,
    action TEXT NOT NULL,
    object TEXT NOT NULL,
    timestamp BIGINT NOT NULL,
    previous TEXT NOT NULL DEFAULT '',
    hash TEXT NOT NULL DEFAULT ''
);
ALTER TABLE audit ADD COLUMN IF NOT EXISTS previous TEXT NOT NULL DEFAULT '';
ALTER TABLE audit ADD COLUMN IF NOT EXISTS hash TEXT NOT NULL DEFAULT '';
";

fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_secs() as i64)
        .unwrap_or(0)
}

fn user(row: &Row) -> User {
    User {
        id: row.get::<_, i64>(0) as u64,
        email: row.get(1),
        password_hash: row.get(2),
        role: row.get(3),
    }
}

fn metadata(row: &Row) -> SecretMetadata {
    SecretMetadata {
        name: row.get(0),
        store: row.get(1),
        kind: row.get(2),
        version: row.get::<_, i64>(3) as u64,
        content_type: row.get(4),
        blob_key: row.get(5),
        updated_at: row.get::<_, i64>(6) as u64,
    }
}

struct PoolState {
    idle: Vec<Client>,
    /// Idle plus checked-out connections.
    total: usize,
}

/// A small blocking connection pool: connections are opened on demand up to
/// `max` and returned when the caller finishes.
struct Pool {
    url: String,
    max: usize,
    state: Mutex<PoolState>,
    available: Condvar,
}

struct Checkout<'a> {
    pool: &'a Pool,
    client: Option<Client>,
}

impl Deref for Checkout<'_> {
    type Target = Client;

    fn deref(&self) -> &Client {
        self.client.as_ref().expect("checked out")
    }
}

impl DerefMut for Checkout<'_> {
    fn deref_mut(&mut self) -> &mut Client {
        self.client.as_mut().expect("checked out")
    }
}

impl Drop for Checkout<'_> {
    fn drop(&mut self) {
        if let Some(client) = self.client.take() {
            if std::thread::panicking() {
                self.pool.discard();
            } else {
                self.pool.checkin(client);
            }
        }
    }
}

impl Pool {
    fn checkout(&self) -> Result<Checkout<'_>, String> {
        let mut state = self.state.lock().expect("postgres pool poisoned");
        loop {
            if let Some(client) = state.idle.pop() {
                return Ok(Checkout {
                    pool: self,
                    client: Some(client),
                });
            }
            if state.total < self.max {
                state.total += 1;
                drop(state);
                return match Client::connect(&self.url, NoTls) {
                    Ok(client) => Ok(Checkout {
                        pool: self,
                        client: Some(client),
                    }),
                    Err(error) => {
                        self.state.lock().expect("postgres pool poisoned").total -= 1;
                        self.available.notify_one();
                        Err(format!("cannot connect to Postgres: {error}"))
                    }
                };
            }
            state = self
                .available
                .wait(state)
                .expect("postgres pool poisoned");
        }
    }

    fn checkin(&self, client: Client) {
        let mut state = self.state.lock().expect("postgres pool poisoned");
        state.idle.push(client);
        self.available.notify_one();
    }

    fn discard(&self) {
        let mut state = self.state.lock().expect("postgres pool poisoned");
        state.total -= 1;
        self.available.notify_one();
    }
}

pub struct PostgresDatabase {
    pool: Pool,
}

impl PostgresDatabase {
    pub fn connect(url: &str) -> Result<Self, String> {
        let mut client =
            Client::connect(url, NoTls).map_err(|e| format!("cannot connect to Postgres: {e}"))?;
        // Replicas may start together: serialize schema creation.
        client
            .batch_execute("SELECT pg_advisory_lock(7302)")
            .map_err(|e| format!("cannot lock the database: {e}"))?;
        let schema = client
            .batch_execute(SCHEMA)
            .map_err(|e| format!("cannot initialize the database: {e}"));
        let _ = client.batch_execute("SELECT pg_advisory_unlock(7302)");
        schema?;
        let max = std::env::var("SECRET_STORE_POSTGRES_POOL")
            .ok()
            .and_then(|value| value.parse().ok())
            .filter(|value| *value > 0)
            .unwrap_or(8);
        Ok(Self {
            pool: Pool {
                url: url.to_string(),
                max,
                state: Mutex::new(PoolState {
                    idle: vec![client],
                    total: 1,
                }),
                available: Condvar::new(),
            },
        })
    }

    /// Runs `f` with a pooled client. The sync client drives its own runtime,
    /// so inside the server's async runtime the thread is handed over first.
    fn with_client<T>(&self, f: impl FnOnce(&mut Client) -> Result<T, String>) -> Result<T, String> {
        let run = || {
            let mut client = self.pool.checkout()?;
            f(&mut client)
        };
        match tokio::runtime::Handle::try_current() {
            Ok(_) => tokio::task::block_in_place(run),
            Err(_) => run(),
        }
    }
}

impl Database for PostgresDatabase {
    fn create_user(&self, email: &str, password_hash: &str, role: &str) -> Result<u64, String> {
        self.with_client(|client| {
            let row = client
                .query_one(
                    "INSERT INTO users (email, password_hash, role, created_at)
                     VALUES ($1, $2, $3, $4) RETURNING id",
                    &[&email, &password_hash, &role, &now()],
                )
                .map_err(|e| e.to_string())?;
            Ok(row.get::<_, i64>(0) as u64)
    
        })
    }
    fn user_by_email(&self, email: &str) -> Result<Option<User>, String> {
        self.with_client(|client| {
            let row = client
                .query_opt(
                    "SELECT id, email, password_hash, role FROM users WHERE email = $1",
                    &[&email],
                )
                .map_err(|e| e.to_string())?;
            Ok(row.as_ref().map(user))
    
        })
    }
    fn set_identity(&self, user: u64, public_key: &[u8], fingerprint: &str) -> Result<(), String> {
        self.with_client(|client| {
            client
                .execute(
                    "INSERT INTO identities (user_id, public_key, fingerprint) VALUES ($1, $2, $3)
                     ON CONFLICT (user_id) DO UPDATE SET public_key = $2, fingerprint = $3",
                    &[&(user as i64), &public_key, &fingerprint],
                )
                .map(|_| ())
                .map_err(|e| e.to_string())
    
        })
    }
    fn identity(&self, user_id: u64) -> Result<Option<(Vec<u8>, String)>, String> {
        self.with_client(|client| {
            let row = client
                .query_opt(
                    "SELECT public_key, fingerprint FROM identities WHERE user_id = $1",
                    &[&(user_id as i64)],
                )
                .map_err(|e| e.to_string())?;
            Ok(row.map(|row| (row.get(0), row.get(1))))
    
        })
    }
    fn create_token(&self, user: u64, token_hash: &str) -> Result<(), String> {
        self.with_client(|client| {
            client
                .execute(
                    "INSERT INTO api_tokens (token_hash, user_id, created_at, last_used_at)
                     VALUES ($1, $2, $3, $3)",
                    &[&token_hash, &(user as i64), &now()],
                )
                .map(|_| ())
                .map_err(|e| e.to_string())
    
        })
    }
    fn delete_token(&self, token_hash: &str) -> Result<(), String> {
        self.with_client(|client| {
            client
                .execute("DELETE FROM api_tokens WHERE token_hash = $1", &[&token_hash])
                .map(|_| ())
                .map_err(|e| e.to_string())
    
        })
    }
    fn user_by_token_hash(&self, token_hash: &str) -> Result<Option<User>, String> {
        self.with_client(|client| {
            let row = client
                .query_opt(
                    "SELECT users.id, users.email, users.password_hash, users.role,
                            COALESCE(api_tokens.last_used_at, api_tokens.created_at)
                     FROM api_tokens JOIN users ON users.id = api_tokens.user_id
                     WHERE api_tokens.token_hash = $1",
                    &[&token_hash],
                )
                .map_err(|e| e.to_string())?;
            Ok(row.and_then(|row| {
                let created: i64 = row.get(4);
                if now() - created > TOKEN_LIFETIME {
                    None
                } else {
                    Some(user(&row))
                }
            }))
    
        })
    }
    fn touch_token(&self, token_hash: &str) -> Result<(), String> {
        self.with_client(|client| {
            let now = now();
            client
                .execute(
                    "UPDATE api_tokens SET last_used_at = $2
                     WHERE token_hash = $1
                       AND COALESCE(last_used_at, created_at) < $3",
                    &[&token_hash, &now, &(now - TOKEN_TOUCH_INTERVAL)],
                )
                .map(|_| ())
                .map_err(|e| e.to_string())
    
        })
    }
    fn login_attempts(&self, key: &str, window: u64) -> Result<u32, String> {
        self.with_client(|client| {
            let row = client
                .query_opt(
                    "SELECT count, started_at FROM login_attempts WHERE key = $1",
                    &[&key],
                )
                .map_err(|e| e.to_string())?;
            Ok(row
                .map(|row| {
                    let count: i64 = row.get(0);
                    let started: i64 = row.get(1);
                    if now() - started >= window as i64 {
                        0
                    } else {
                        count as u32
                    }
                })
                .unwrap_or(0))
        })
    }

    fn record_login_attempt(&self, key: &str, window: u64) -> Result<u32, String> {
        self.with_client(|client| {
            let now = now();
            let cutoff = now - window as i64;
            let row = client
                .query_one(
                    "INSERT INTO login_attempts (key, count, started_at) VALUES ($1, 1, $2)
                     ON CONFLICT (key) DO UPDATE SET
                       count = CASE WHEN login_attempts.started_at < $3 THEN 1
                                    ELSE login_attempts.count + 1 END,
                       started_at = CASE WHEN login_attempts.started_at < $3 THEN $2
                                         ELSE login_attempts.started_at END
                     RETURNING count",
                    &[&key, &now, &cutoff],
                )
                .map_err(|e| e.to_string())?;
            Ok(row.get::<_, i64>(0) as u32)
        })
    }

    fn clear_login_attempts(&self, key: &str) -> Result<(), String> {
        self.with_client(|client| {
            client
                .execute("DELETE FROM login_attempts WHERE key = $1", &[&key])
                .map(|_| ())
                .map_err(|e| e.to_string())
        })
    }

    fn create_team(&self, name: &str, owner: u64) -> Result<u64, String> {
        self.with_client(|client| {
            let row = client
                .query_one(
                    "INSERT INTO teams (name, created_at) VALUES ($1, $2) RETURNING id",
                    &[&name, &now()],
                )
                .map_err(|e| e.to_string())?;
            let id = row.get::<_, i64>(0);
            client
                .execute(
                    "INSERT INTO team_members (team_id, user_id, role) VALUES ($1, $2, 'admin')",
                    &[&id, &(owner as i64)],
                )
                .map_err(|e| e.to_string())?;
            Ok(id as u64)
    
        })
    }
    fn team_id_by_name(&self, name: &str) -> Result<Option<u64>, String> {
        self.with_client(|client| {
            let row = client
                .query_opt("SELECT id FROM teams WHERE name = $1", &[&name])
                .map_err(|e| e.to_string())?;
            Ok(row.map(|row| row.get::<_, i64>(0) as u64))
    
        })
    }
    fn teams_for_user(&self, user_id: u64) -> Result<Vec<(u64, String, String)>, String> {
        self.with_client(|client| {
            let rows = client
                .query(
                    "SELECT teams.id, teams.name, team_members.role
                     FROM teams JOIN team_members ON team_members.team_id = teams.id
                     WHERE team_members.user_id = $1 ORDER BY teams.name",
                    &[&(user_id as i64)],
                )
                .map_err(|e| e.to_string())?;
            Ok(rows
                .iter()
                .map(|row| (row.get::<_, i64>(0) as u64, row.get(1), row.get(2)))
                .collect())
    
        })
    }
    fn member_role(&self, team: u64, user_id: u64) -> Result<Option<String>, String> {
        self.with_client(|client| {
            let row = client
                .query_opt(
                    "SELECT role FROM team_members WHERE team_id = $1 AND user_id = $2",
                    &[&(team as i64), &(user_id as i64)],
                )
                .map_err(|e| e.to_string())?;
            Ok(row.map(|row| row.get(0)))
    
        })
    }
    fn add_member(&self, team: u64, user_id: u64, role: &str) -> Result<(), String> {
        self.with_client(|client| {
            client
                .execute(
                    "INSERT INTO team_members (team_id, user_id, role) VALUES ($1, $2, $3)
                     ON CONFLICT (team_id, user_id) DO UPDATE SET role = $3",
                    &[&(team as i64), &(user_id as i64), &role],
                )
                .map(|_| ())
                .map_err(|e| e.to_string())
    
        })
    }
    fn remove_member(&self, team: u64, user_id: u64) -> Result<(), String> {
        self.with_client(|client| {
            client
                .execute(
                    "DELETE FROM team_members WHERE team_id = $1 AND user_id = $2",
                    &[&(team as i64), &(user_id as i64)],
                )
                .map_err(|e| e.to_string())?;
            client
                .execute(
                    "DELETE FROM wrapped_keys WHERE owner = $1 AND user_id = $2",
                    &[&format!("team:{team}"), &(user_id as i64)],
                )
                .map_err(|e| e.to_string())?;
            Ok(())
    
        })
    }
    fn members(&self, team: u64) -> Result<Vec<Member>, String> {
        self.with_client(|client| {
            let rows = client
                .query(
                    "SELECT users.id, users.email, team_members.role,
                            identities.fingerprint, identities.public_key
                     FROM team_members
                     JOIN users ON users.id = team_members.user_id
                     LEFT JOIN identities ON identities.user_id = users.id
                     WHERE team_members.team_id = $1 ORDER BY users.email",
                    &[&(team as i64)],
                )
                .map_err(|e| e.to_string())?;
            Ok(rows
                .iter()
                .map(|row| Member {
                    id: row.get::<_, i64>(0) as u64,
                    email: row.get(1),
                    role: row.get(2),
                    fingerprint: row.get(3),
                    public_key: row.get(4),
                })
                .collect())
    
        })
    }
    fn users(&self) -> Result<Vec<User>, String> {
        self.with_client(|client| {
            let rows = client
                .query(
                    "SELECT id, email, password_hash, role FROM users ORDER BY email",
                    &[],
                )
                .map_err(|e| e.to_string())?;
            Ok(rows.iter().map(user).collect())
    
        })
    }
    fn set_user_role(&self, user_id: u64, role: &str) -> Result<(), String> {
        self.with_client(|client| {
            client
                .execute(
                    "UPDATE users SET role = $2 WHERE id = $1",
                    &[&(user_id as i64), &role],
                )
                .map(|_| ())
                .map_err(|e| e.to_string())
    
        })
    }
    fn teams(&self) -> Result<Vec<(u64, String)>, String> {
        self.with_client(|client| {
            let rows = client
                .query("SELECT id, name FROM teams ORDER BY name", &[])
                .map_err(|e| e.to_string())?;
            Ok(rows
                .iter()
                .map(|row| (row.get::<_, i64>(0) as u64, row.get(1)))
                .collect())
    
        })
    }
    fn audit(&self, actor: &str, action: &str, object: &str) -> Result<(), String> {
        self.with_client(|client| {
            client.batch_execute("BEGIN").map_err(|e| e.to_string())?;
            // One chain across connections and replicas.
            let result: Result<(), String> = (|| {
                client
                    .execute("SELECT pg_advisory_xact_lock(7301)", &[])
                    .map_err(|e| e.to_string())?;
                let previous = client
                    .query_opt("SELECT hash FROM audit ORDER BY id DESC LIMIT 1", &[])
                    .map_err(|e| e.to_string())?
                    .map(|row| row.get::<_, String>(0))
                    .unwrap_or_default();
                let entry = crate::db::AuditEntry::chained(
                    actor,
                    action,
                    object,
                    now() as u64,
                    previous,
                );
                client
                    .execute(
                        "INSERT INTO audit (actor, action, object, timestamp, previous, hash)
                         VALUES ($1, $2, $3, $4, $5, $6)",
                        &[
                            &entry.actor,
                            &entry.action,
                            &entry.object,
                            &(entry.timestamp as i64),
                            &entry.previous,
                            &entry.hash,
                        ],
                    )
                    .map(|_| ())
                    .map_err(|e| e.to_string())
            })();
            match result {
                Ok(()) => client.batch_execute("COMMIT").map_err(|e| e.to_string()),
                Err(error) => {
                    let _ = client.batch_execute("ROLLBACK");
                    Err(error)
                }
            }
        })
    }
    fn audit_entries(&self, limit: usize) -> Result<Vec<AuditEntry>, String> {
        self.with_client(|client| {
            let rows = client
                .query(
                    "SELECT actor, action, object, timestamp, previous, hash
                     FROM audit ORDER BY id DESC LIMIT $1",
                    &[&(limit as i64)],
                )
                .map_err(|e| e.to_string())?;
            Ok(rows
                .iter()
                .map(|row| AuditEntry {
                    actor: row.get(0),
                    action: row.get(1),
                    object: row.get(2),
                    timestamp: row.get::<_, i64>(3) as u64,
                    previous: row.get(4),
                    hash: row.get(5),
                })
                .collect())
    
        })
    }
    fn put_wrapped_key(
        &self,
        owner: &str,
        user_id: u64,
        key_type: &str,
        ciphertext: &[u8],
    ) -> Result<(), String> {
        self.with_client(|client| {
            client
                .execute(
                    "INSERT INTO wrapped_keys (owner, user_id, key_type, ciphertext)
                     VALUES ($1, $2, $3, $4)
                     ON CONFLICT (owner, user_id, key_type) DO UPDATE SET ciphertext = $4",
                    &[&owner, &(user_id as i64), &key_type, &ciphertext],
                )
                .map(|_| ())
                .map_err(|e| e.to_string())
    
        })
    }
    fn wrapped_key(
        &self,
        owner: &str,
        user_id: u64,
        key_type: &str,
    ) -> Result<Option<Vec<u8>>, String> {
        self.with_client(|client| {
            let row = client
                .query_opt(
                    "SELECT ciphertext FROM wrapped_keys
                     WHERE owner = $1 AND user_id = $2 AND key_type = $3",
                    &[&owner, &(user_id as i64), &key_type],
                )
                .map_err(|e| e.to_string())?;
            Ok(row.map(|row| row.get(0)))
    
        })
    }
    fn put_secret(
        &self,
        owner: &str,
        name: &str,
        store: &str,
        kind: &str,
        content_type: &str,
        blob_key: &str,
    ) -> Result<u64, String> {
        self.with_client(|client| {
            let row = client
                .query_one(
                    "INSERT INTO secrets (owner, store, kind, name, version, content_type, blob_key, created_at, updated_at)
                     VALUES ($1, $2, $3, $4, 1, $5, $6, $7, $7)
                     ON CONFLICT (owner, name) DO UPDATE SET
                         store = $2, kind = $3, version = secrets.version + 1,
                         content_type = $5, blob_key = $6, updated_at = $7
                     RETURNING version",
                    &[&owner, &store, &kind, &name, &content_type, &blob_key, &now()],
                )
                .map_err(|e| e.to_string())?;
            Ok(row.get::<_, i64>(0) as u64)
    
        })
    }
    fn secret(&self, owner: &str, name: &str) -> Result<Option<SecretMetadata>, String> {
        self.with_client(|client| {
            let row = client
                .query_opt(
                    "SELECT name, store, kind, version, content_type, blob_key, updated_at
                     FROM secrets WHERE owner = $1 AND name = $2",
                    &[&owner, &name],
                )
                .map_err(|e| e.to_string())?;
            Ok(row.as_ref().map(metadata))
    
        })
    }
    fn secrets(&self, owner: &str) -> Result<Vec<SecretMetadata>, String> {
        self.with_client(|client| {
            let rows = client
                .query(
                    "SELECT name, store, kind, version, content_type, blob_key, updated_at
                     FROM secrets WHERE owner = $1 ORDER BY name",
                    &[&owner],
                )
                .map_err(|e| e.to_string())?;
            Ok(rows.iter().map(metadata).collect())
    
        })
    }


}

#[cfg(test)]
mod tests {
    use super::*;

    /// Runs against $SECRET_STORE_TEST_POSTGRES when it is set.
    #[test]
    fn serves_concurrent_queries() {
        let Ok(url) = std::env::var("SECRET_STORE_TEST_POSTGRES") else {
            return;
        };
        let database = std::sync::Arc::new(PostgresDatabase::connect(&url).unwrap());
        let email = format!("concurrent-{}@example.com", std::process::id());
        let _ = database.create_user(&email, "hash", "user");
        let mut handles = Vec::new();
        for _ in 0..4 {
            let database = database.clone();
            let email = email.clone();
            handles.push(std::thread::spawn(move || {
                for _ in 0..10 {
                    database.user_by_email(&email).unwrap();
                }
            }));
        }
        for handle in handles {
            handle.join().unwrap();
        }
    }

    /// Runs against $SECRET_STORE_TEST_POSTGRES when it is set.
    #[test]
    fn roundtrips_when_a_database_is_available() {
        let Ok(url) = std::env::var("SECRET_STORE_TEST_POSTGRES") else {
            return;
        };
        let database = PostgresDatabase::connect(&url).unwrap();
        let email = format!("test-{}@example.com", std::process::id());
        let user = database.create_user(&email, "hash", "user").unwrap();
        assert_eq!(database.user_by_email(&email).unwrap().unwrap().id, user);

        database.create_token(user, &format!("token-{user}")).unwrap();
        assert_eq!(
            database.user_by_token_hash(&format!("token-{user}")).unwrap().unwrap().id,
            user
        );
        database.touch_token(&format!("token-{user}")).unwrap();
        database.touch_token("missing-token").unwrap();

        let attempt = format!("login-{}", std::process::id());
        assert_eq!(database.record_login_attempt(&attempt, 60).unwrap(), 1);
        assert_eq!(database.record_login_attempt(&attempt, 60).unwrap(), 2);
        assert_eq!(database.login_attempts(&attempt, 60).unwrap(), 2);
        database.clear_login_attempts(&attempt).unwrap();
        assert_eq!(database.login_attempts(&attempt, 60).unwrap(), 0);

        let team_name = format!("team-{}", std::process::id());
        let team = database.create_team(&team_name, user).unwrap();
        assert_eq!(database.team_id_by_name(&team_name).unwrap(), Some(team));
        assert_eq!(database.member_role(team, user).unwrap().unwrap(), "admin");

        let owner = format!("team:{team}");
        database
            .put_wrapped_key(&owner, user, "team", b"wrapped")
            .unwrap();
        assert_eq!(database.wrapped_key(&owner, user, "team").unwrap(), Some(b"wrapped".to_vec()));

        assert_eq!(
            database
                .put_secret(&owner, "apple", "apple", "certificate", "application/pkcs12", "blob/1")
                .unwrap(),
            1
        );
        assert_eq!(
            database
                .put_secret(&owner, "apple", "apple", "certificate", "application/pkcs12", "blob/2")
                .unwrap(),
            2
        );
        assert_eq!(database.secret(&owner, "apple").unwrap().unwrap().version, 2);

        database.audit(&email, "test", "object").unwrap();
        let entries = database.audit_entries(100).unwrap();
        assert!(!entries.is_empty());
        crate::db::verify_audit(&entries).unwrap();

        database.remove_member(team, user).unwrap();
        assert!(database.member_role(team, user).unwrap().is_none());
    }
}
