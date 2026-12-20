//! Embedded database behind a small typed API.
//!
//! `redb` is a pure-Rust embedded store, so the server builds hermetically
//! without a C toolchain. The methods are the seam for other database
//! backends (SQLite, Postgres) later.

use std::sync::Arc;

use redb::{Database as Redb, ReadableDatabase, ReadableTable, TableDefinition};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

const USERS: TableDefinition<u64, &str> = TableDefinition::new("users");
const USERS_BY_EMAIL: TableDefinition<&str, u64> = TableDefinition::new("users_by_email");
const TOKENS: TableDefinition<&str, &str> = TableDefinition::new("tokens");
const IDENTITIES: TableDefinition<u64, &str> = TableDefinition::new("identities");
const TEAMS: TableDefinition<u64, &str> = TableDefinition::new("teams");
const TEAMS_BY_NAME: TableDefinition<&str, u64> = TableDefinition::new("teams_by_name");
const MEMBERS: TableDefinition<(u64, u64), &str> = TableDefinition::new("members");
const WRAPPED_KEYS: TableDefinition<(&str, u64, &str), &[u8]> =
    TableDefinition::new("wrapped_keys");
const SECRETS: TableDefinition<(&str, &str), &str> = TableDefinition::new("secrets");
const AUDIT: TableDefinition<u64, &str> = TableDefinition::new("audit");
const NEXT_ID: TableDefinition<&str, u64> = TableDefinition::new("next_id");
const LOGIN_ATTEMPTS: TableDefinition<&str, &str> = TableDefinition::new("login_attempts");

/// Tokens expire after this long (seconds) without use.
const TOKEN_LIFETIME: u64 = 30 * 24 * 60 * 60;

/// Rewriting a token's last use on every request would be a write per call;
/// one update per hour keeps the sliding expiry accurate enough.
const TOKEN_TOUCH_INTERVAL: u64 = 60 * 60;

fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|elapsed| elapsed.as_secs())
        .unwrap_or(0)
}

#[derive(Clone, Debug)]
pub struct User {
    pub id: u64,
    pub email: String,
    pub password_hash: String,
    pub role: String,
}

#[derive(Serialize, Deserialize)]
struct UserRecord {
    email: String,
    password_hash: String,
    role: String,
}

#[derive(Clone, Debug)]
pub struct Member {
    pub id: u64,
    pub email: String,
    pub role: String,
    pub fingerprint: Option<String>,
    pub public_key: Option<Vec<u8>>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SecretMetadata {
    pub name: String,
    pub store: String,
    pub kind: String,
    pub version: u64,
    pub content_type: String,
    pub blob_key: String,
    pub updated_at: u64,
}

#[derive(Serialize, Deserialize)]
struct IdentityRecord {
    public_key: Vec<u8>,
    fingerprint: String,
}

#[derive(Serialize, Deserialize)]
struct TokenRecord {
    user: u64,
    created_at: u64,
    #[serde(default)]
    last_used_at: u64,
}

impl TokenRecord {
    fn last_used(&self) -> u64 {
        self.last_used_at.max(self.created_at)
    }
}

#[derive(Serialize, Deserialize)]
struct LoginAttempts {
    count: u32,
    started_at: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AuditEntry {
    pub actor: String,
    pub action: String,
    pub object: String,
    pub timestamp: u64,
    /// Hash of the previous entry (empty for entries written before chaining).
    #[serde(default)]
    pub previous: String,
    /// Hash of this entry (empty for entries written before chaining).
    #[serde(default)]
    pub hash: String,
}

impl AuditEntry {
    pub(crate) fn chained(
        actor: &str,
        action: &str,
        object: &str,
        timestamp: u64,
        previous: String,
    ) -> Self {
        let mut entry = AuditEntry {
            actor: actor.to_string(),
            action: action.to_string(),
            object: object.to_string(),
            timestamp,
            previous,
            hash: String::new(),
        };
        entry.hash = entry.compute_hash();
        entry
    }

    fn compute_hash(&self) -> String {
        let mut hasher = Sha256::new();
        hasher.update(b"secretctl audit v1\n");
        hasher.update(self.previous.as_bytes());
        hasher.update(b"\n");
        hasher.update(self.actor.as_bytes());
        hasher.update(b"\n");
        hasher.update(self.action.as_bytes());
        hasher.update(b"\n");
        hasher.update(self.object.as_bytes());
        hasher.update(b"\n");
        hasher.update(self.timestamp.to_be_bytes());
        hasher.finalize().iter().map(|byte| format!("{byte:02x}")).collect()
    }
}

/// Verifies a newest-first audit chain up to the first pre-chain entry.
pub fn verify_audit(entries: &[AuditEntry]) -> Result<(), String> {
    let mut newer: Option<&AuditEntry> = None;
    for entry in entries {
        if entry.hash.is_empty() {
            // Entries written before the chain existed are not verifiable.
            return Ok(());
        }
        if entry.compute_hash() != entry.hash {
            return Err(format!("audit entry {} was modified", entry.action));
        }
        if let Some(newer) = newer {
            if entry.hash != newer.previous {
                return Err(format!(
                    "audit entry {} has a broken chain link",
                    newer.action
                ));
            }
        }
        newer = Some(entry);
    }
    Ok(())
}

#[derive(Clone)]
pub struct RedbDatabase {
    inner: Arc<Redb>,
}

impl Database for RedbDatabase {

    fn create_user(&self, email: &str, password_hash: &str, role: &str) -> Result<u64, String> {
        let write = self.inner.begin_write().map_err(|e| e.to_string())?;
        let id = self.next_id(&write, "users")?;
        let record = serde_json::to_string(&UserRecord {
            email: email.to_string(),
            password_hash: password_hash.to_string(),
            role: role.to_string(),
        })
        .map_err(|e| e.to_string())?;
        {
            let mut users = write.open_table(USERS).map_err(|e| e.to_string())?;
            users.insert(id, record.as_str()).map_err(|e| e.to_string())?;
            let mut by_email = write.open_table(USERS_BY_EMAIL).map_err(|e| e.to_string())?;
            by_email.insert(email, id).map_err(|e| e.to_string())?;
        }
        write.commit().map_err(|e| e.to_string())?;
        Ok(id)
    }
    fn user_by_email(&self, email: &str) -> Result<Option<User>, String> {
        let read = self.inner.begin_read().map_err(|e| e.to_string())?;
        let by_email = read.open_table(USERS_BY_EMAIL).map_err(|e| e.to_string())?;
        let id = by_email
            .get(email)
            .map_err(|e| e.to_string())?
            .map(|value| value.value());
        drop(by_email);
        match id {
            Some(id) => Self::user_from(&read, id),
            None => Ok(None),
        }
    }
    fn set_identity(&self, user: u64, public_key: &[u8], fingerprint: &str) -> Result<(), String> {
        let write = self.inner.begin_write().map_err(|e| e.to_string())?;
        {
            let mut identities = write.open_table(IDENTITIES).map_err(|e| e.to_string())?;
            let record = serde_json::to_string(&IdentityRecord {
                public_key: public_key.to_vec(),
                fingerprint: fingerprint.to_string(),
            })
            .map_err(|e| e.to_string())?;
            identities
                .insert(user, record.as_str())
                .map_err(|e| e.to_string())?;
        }
        write.commit().map_err(|e| e.to_string())
    }
    fn identity(&self, user: u64) -> Result<Option<(Vec<u8>, String)>, String> {
        let read = self.inner.begin_read().map_err(|e| e.to_string())?;
        let identities = read.open_table(IDENTITIES).map_err(|e| e.to_string())?;
        let record = identities
            .get(user)
            .map_err(|e| e.to_string())?
            .map(|value| value.value().to_string());
        drop(identities);
        match record {
            Some(record) => {
                let record: IdentityRecord =
                    serde_json::from_str(&record).map_err(|e| e.to_string())?;
                Ok(Some((record.public_key, record.fingerprint)))
            }
            None => Ok(None),
        }
    }
    fn create_token(&self, user: u64, token_hash: &str) -> Result<(), String> {
        let write = self.inner.begin_write().map_err(|e| e.to_string())?;
        {
            let record = serde_json::to_string(&TokenRecord {
                user,
                created_at: now(),
                last_used_at: now(),
            })
            .map_err(|e| e.to_string())?;
            let mut tokens = write.open_table(TOKENS).map_err(|e| e.to_string())?;
            tokens
                .insert(token_hash, record.as_str())
                .map_err(|e| e.to_string())?;
        }
        write.commit().map_err(|e| e.to_string())
    }
    fn delete_token(&self, token_hash: &str) -> Result<(), String> {
        let write = self.inner.begin_write().map_err(|e| e.to_string())?;
        {
            let mut tokens = write.open_table(TOKENS).map_err(|e| e.to_string())?;
            tokens.remove(token_hash).map_err(|e| e.to_string())?;
        }
        write.commit().map_err(|e| e.to_string())
    }
    fn user_by_token_hash(&self, token_hash: &str) -> Result<Option<User>, String> {
        let read = self.inner.begin_read().map_err(|e| e.to_string())?;
        let tokens = read.open_table(TOKENS).map_err(|e| e.to_string())?;
        let record = tokens
            .get(token_hash)
            .map_err(|e| e.to_string())?
            .map(|value| value.value().to_string());
        drop(tokens);
        let Some(record) = record else {
            return Ok(None);
        };
        let record: TokenRecord = serde_json::from_str(&record).map_err(|e| e.to_string())?;
        if now().saturating_sub(record.last_used()) > TOKEN_LIFETIME {
            return Ok(None);
        }
        Self::user_from(&read, record.user)
    }
    fn touch_token(&self, token_hash: &str) -> Result<(), String> {
        let record = {
            let read = self.inner.begin_read().map_err(|e| e.to_string())?;
            let tokens = read.open_table(TOKENS).map_err(|e| e.to_string())?;
            tokens
                .get(token_hash)
                .map_err(|e| e.to_string())?
                .map(|value| value.value().to_string())
        };
        let Some(record) = record else {
            return Ok(());
        };
        let mut record: TokenRecord = serde_json::from_str(&record).map_err(|e| e.to_string())?;
        if now().saturating_sub(record.last_used()) < TOKEN_TOUCH_INTERVAL {
            return Ok(());
        }
        record.last_used_at = now();
        let record = serde_json::to_string(&record).map_err(|e| e.to_string())?;
        let write = self.inner.begin_write().map_err(|e| e.to_string())?;
        {
            let mut tokens = write.open_table(TOKENS).map_err(|e| e.to_string())?;
            tokens
                .insert(token_hash, record.as_str())
                .map_err(|e| e.to_string())?;
        }
        write.commit().map_err(|e| e.to_string())
    }
    fn login_attempts(&self, key: &str, window: u64) -> Result<u32, String> {
        let read = self.inner.begin_read().map_err(|e| e.to_string())?;
        let attempts = read.open_table(LOGIN_ATTEMPTS).map_err(|e| e.to_string())?;
        let record = attempts
            .get(key)
            .map_err(|e| e.to_string())?
            .map(|value| value.value().to_string());
        drop(attempts);
        match record {
            Some(record) => {
                let record: LoginAttempts =
                    serde_json::from_str(&record).map_err(|e| e.to_string())?;
                if now().saturating_sub(record.started_at) >= window {
                    Ok(0)
                } else {
                    Ok(record.count)
                }
            }
            None => Ok(0),
        }
    }

    fn record_login_attempt(&self, key: &str, window: u64) -> Result<u32, String> {
        let write = self.inner.begin_write().map_err(|e| e.to_string())?;
        let count = {
            let mut attempts = write.open_table(LOGIN_ATTEMPTS).map_err(|e| e.to_string())?;
            let record = attempts
                .get(key)
                .map_err(|e| e.to_string())?
                .map(|value| value.value().to_string());
            let mut record = match record {
                Some(record) => serde_json::from_str::<LoginAttempts>(&record)
                    .map_err(|e| e.to_string())?,
                None => LoginAttempts {
                    count: 0,
                    started_at: now(),
                },
            };
            if now().saturating_sub(record.started_at) >= window {
                record = LoginAttempts {
                    count: 0,
                    started_at: now(),
                };
            }
            record.count += 1;
            let text = serde_json::to_string(&record).map_err(|e| e.to_string())?;
            attempts
                .insert(key, text.as_str())
                .map_err(|e| e.to_string())?;
            record.count
        };
        write.commit().map_err(|e| e.to_string())?;
        Ok(count)
    }

    fn clear_login_attempts(&self, key: &str) -> Result<(), String> {
        let write = self.inner.begin_write().map_err(|e| e.to_string())?;
        {
            let mut attempts = write.open_table(LOGIN_ATTEMPTS).map_err(|e| e.to_string())?;
            attempts.remove(key).map_err(|e| e.to_string())?;
        }
        write.commit().map_err(|e| e.to_string())
    }

    fn create_team(&self, name: &str, owner: u64) -> Result<u64, String> {
        let write = self.inner.begin_write().map_err(|e| e.to_string())?;
        let id = self.next_id(&write, "teams")?;
        {
            let mut teams = write.open_table(TEAMS).map_err(|e| e.to_string())?;
            teams.insert(id, name).map_err(|e| e.to_string())?;
            let mut by_name = write.open_table(TEAMS_BY_NAME).map_err(|e| e.to_string())?;
            by_name.insert(name, id).map_err(|e| e.to_string())?;
            let mut members = write.open_table(MEMBERS).map_err(|e| e.to_string())?;
            members.insert((id, owner), "admin").map_err(|e| e.to_string())?;
        }
        write.commit().map_err(|e| e.to_string())?;
        Ok(id)
    }
    fn team_id_by_name(&self, name: &str) -> Result<Option<u64>, String> {
        let read = self.inner.begin_read().map_err(|e| e.to_string())?;
        let by_name = read.open_table(TEAMS_BY_NAME).map_err(|e| e.to_string())?;
        Ok(by_name
            .get(name)
            .map_err(|e| e.to_string())?
            .map(|value| value.value()))
    }
    fn teams_for_user(&self, user: u64) -> Result<Vec<(u64, String, String)>, String> {
        let read = self.inner.begin_read().map_err(|e| e.to_string())?;
        let members = read.open_table(MEMBERS).map_err(|e| e.to_string())?;
        let teams = read.open_table(TEAMS).map_err(|e| e.to_string())?;
        let mut result = Vec::new();
        for member in members.iter().map_err(|e| e.to_string())? {
            let (key, role) = member.map_err(|e| e.to_string())?;
            let (team, member_user) = key.value();
            if member_user != user {
                continue;
            }
            if let Some(name) = teams
                .get(team)
                .map_err(|e| e.to_string())?
                .map(|value| value.value().to_string())
            {
                result.push((team, name, role.value().to_string()));
            }
        }
        result.sort_by(|a, b| a.1.cmp(&b.1));
        Ok(result)
    }
    fn member_role(&self, team: u64, user: u64) -> Result<Option<String>, String> {
        let read = self.inner.begin_read().map_err(|e| e.to_string())?;
        let members = read.open_table(MEMBERS).map_err(|e| e.to_string())?;
        Ok(members
            .get((team, user))
            .map_err(|e| e.to_string())?
            .map(|value| value.value().to_string()))
    }
    fn add_member(&self, team: u64, user: u64, role: &str) -> Result<(), String> {
        let write = self.inner.begin_write().map_err(|e| e.to_string())?;
        {
            let mut members = write.open_table(MEMBERS).map_err(|e| e.to_string())?;
            members
                .insert((team, user), role)
                .map_err(|e| e.to_string())?;
        }
        write.commit().map_err(|e| e.to_string())
    }
    fn remove_member(&self, team: u64, user: u64) -> Result<(), String> {
        let write = self.inner.begin_write().map_err(|e| e.to_string())?;
        {
            let mut members = write.open_table(MEMBERS).map_err(|e| e.to_string())?;
            members.remove((team, user)).map_err(|e| e.to_string())?;
            let mut keys = write.open_table(WRAPPED_KEYS).map_err(|e| e.to_string())?;
            keys.remove((format!("team:{team}").as_str(), user, "team"))
                .map_err(|e| e.to_string())?;
        }
        write.commit().map_err(|e| e.to_string())
    }
    fn members(&self, team: u64) -> Result<Vec<Member>, String> {
        let read = self.inner.begin_read().map_err(|e| e.to_string())?;
        let members = read.open_table(MEMBERS).map_err(|e| e.to_string())?;
        let identities = read.open_table(IDENTITIES).map_err(|e| e.to_string())?;
        let mut result = Vec::new();
        for member in members.iter().map_err(|e| e.to_string())? {
            let (key, role) = member.map_err(|e| e.to_string())?;
            let (member_team, user) = key.value();
            if member_team != team {
                continue;
            }
            let Some(user) = Self::user_from(&read, user)? else {
                continue;
            };
            let identity = identities
                .get(user.id)
                .map_err(|e| e.to_string())?
                .and_then(|value| serde_json::from_str::<IdentityRecord>(value.value()).ok());
            result.push(Member {
                id: user.id,
                email: user.email,
                role: role.value().to_string(),
                fingerprint: identity.as_ref().map(|record| record.fingerprint.clone()),
                public_key: identity.map(|record| record.public_key),
            });
        }
        result.sort_by(|a, b| a.email.cmp(&b.email));
        Ok(result)
    }
    fn users(&self) -> Result<Vec<User>, String> {
        let read = self.inner.begin_read().map_err(|e| e.to_string())?;
        let users = read.open_table(USERS).map_err(|e| e.to_string())?;
        let mut ids = Vec::new();
        for entry in users.iter().map_err(|e| e.to_string())? {
            ids.push(entry.map_err(|e| e.to_string())?.0.value());
        }
        drop(users);
        let mut result = Vec::new();
        for id in ids {
            if let Some(user) = Self::user_from(&read, id)? {
                result.push(user);
            }
        }
        result.sort_by(|a, b| a.email.cmp(&b.email));
        Ok(result)
    }
    fn set_user_role(&self, user: u64, role: &str) -> Result<(), String> {
        let read = self.inner.begin_read().map_err(|e| e.to_string())?;
        let users = read.open_table(USERS).map_err(|e| e.to_string())?;
        let record = users
            .get(user)
            .map_err(|e| e.to_string())?
            .map(|value| value.value().to_string());
        drop(users);
        drop(read);
        let Some(record) = record else {
            return Err("no such user".to_string());
        };
        let mut record: UserRecord = serde_json::from_str(&record).map_err(|e| e.to_string())?;
        record.role = role.to_string();

        let write = self.inner.begin_write().map_err(|e| e.to_string())?;
        {
            let mut users = write.open_table(USERS).map_err(|e| e.to_string())?;
            users
                .insert(user, serde_json::to_string(&record).map_err(|e| e.to_string())?.as_str())
                .map_err(|e| e.to_string())?;
        }
        write.commit().map_err(|e| e.to_string())
    }
    fn teams(&self) -> Result<Vec<(u64, String)>, String> {
        let read = self.inner.begin_read().map_err(|e| e.to_string())?;
        let teams = read.open_table(TEAMS).map_err(|e| e.to_string())?;
        let mut result = Vec::new();
        for entry in teams.iter().map_err(|e| e.to_string())? {
            let (id, name) = entry.map_err(|e| e.to_string())?;
            result.push((id.value(), name.value().to_string()));
        }
        result.sort_by(|a, b| a.1.cmp(&b.1));
        Ok(result)
    }
    fn audit(&self, actor: &str, action: &str, object: &str) -> Result<(), String> {
        let write = self.inner.begin_write().map_err(|e| e.to_string())?;
        let id = self.next_id(&write, "audit")?;
        {
            let mut audit = write.open_table(AUDIT).map_err(|e| e.to_string())?;
            let previous = audit
                .get(id.saturating_sub(1))
                .map_err(|e| e.to_string())?
                .map(|value| serde_json::from_str::<AuditEntry>(value.value()))
                .transpose()
                .map_err(|e| e.to_string())?
                .map(|entry| entry.hash)
                .unwrap_or_default();
            let entry = AuditEntry::chained(actor, action, object, now(), previous);
            audit
                .insert(id, serde_json::to_string(&entry).map_err(|e| e.to_string())?.as_str())
                .map_err(|e| e.to_string())?;
        }
        write.commit().map_err(|e| e.to_string())
    }
    fn audit_entries(&self, limit: usize) -> Result<Vec<AuditEntry>, String> {
        let read = self.inner.begin_read().map_err(|e| e.to_string())?;
        let audit = read.open_table(AUDIT).map_err(|e| e.to_string())?;
        let mut result = Vec::new();
        for entry in audit.iter().map_err(|e| e.to_string())?.rev().take(limit) {
            let (_, value) = entry.map_err(|e| e.to_string())?;
            result.push(serde_json::from_str(value.value()).map_err(|e| e.to_string())?);
        }
        Ok(result)
    }
    fn put_wrapped_key(
        &self,
        owner: &str,
        user: u64,
        key_type: &str,
        ciphertext: &[u8],
    ) -> Result<(), String> {
        let write = self.inner.begin_write().map_err(|e| e.to_string())?;
        {
            let mut keys = write.open_table(WRAPPED_KEYS).map_err(|e| e.to_string())?;
            keys.insert((owner, user, key_type), ciphertext)
                .map_err(|e| e.to_string())?;
        }
        write.commit().map_err(|e| e.to_string())
    }
    fn wrapped_key(
        &self,
        owner: &str,
        user: u64,
        key_type: &str,
    ) -> Result<Option<Vec<u8>>, String> {
        let read = self.inner.begin_read().map_err(|e| e.to_string())?;
        let keys = read.open_table(WRAPPED_KEYS).map_err(|e| e.to_string())?;
        Ok(keys
            .get((owner, user, key_type))
            .map_err(|e| e.to_string())?
            .map(|value| value.value().to_vec()))
    }
    #[allow(clippy::too_many_arguments)]
    fn put_secret(
        &self,
        owner: &str,
        name: &str,
        store: &str,
        kind: &str,
        content_type: &str,
        blob_key: &str,
    ) -> Result<u64, String> {
        let write = self.inner.begin_write().map_err(|e| e.to_string())?;
        let version = {
            let mut secrets = write.open_table(SECRETS).map_err(|e| e.to_string())?;
            let previous = secrets
                .get((owner, name))
                .map_err(|e| e.to_string())?
                .map(|value| serde_json::from_str::<SecretMetadata>(value.value()))
                .transpose()
                .map_err(|e| e.to_string())?;
            let version = previous.as_ref().map(|p| p.version + 1).unwrap_or(1);
            let metadata = SecretMetadata {
                name: name.to_string(),
                store: store.to_string(),
                kind: kind.to_string(),
                version,
                content_type: content_type.to_string(),
                blob_key: blob_key.to_string(),
                updated_at: now(),
            };
            secrets
                .insert(
                    (owner, name),
                    serde_json::to_string(&metadata)
                        .map_err(|e| e.to_string())?
                        .as_str(),
                )
                .map_err(|e| e.to_string())?;
            version
        };
        write.commit().map_err(|e| e.to_string())?;
        Ok(version)
    }
    fn secret(&self, owner: &str, name: &str) -> Result<Option<SecretMetadata>, String> {
        let read = self.inner.begin_read().map_err(|e| e.to_string())?;
        let secrets = read.open_table(SECRETS).map_err(|e| e.to_string())?;
        secrets
            .get((owner, name))
            .map_err(|e| e.to_string())?
            .map(|value| serde_json::from_str(value.value()).map_err(|e| e.to_string()))
            .transpose()
    }
    fn secrets(&self, owner: &str) -> Result<Vec<SecretMetadata>, String> {
        let read = self.inner.begin_read().map_err(|e| e.to_string())?;
        let secrets = read.open_table(SECRETS).map_err(|e| e.to_string())?;
        let mut result = Vec::new();
        for entry in secrets.iter().map_err(|e| e.to_string())? {
            let (key, value) = entry.map_err(|e| e.to_string())?;
            if key.value().0 != owner {
                continue;
            }
            result.push(serde_json::from_str(value.value()).map_err(|e| e.to_string())?);
        }
        result.sort_by(|a: &SecretMetadata, b| a.name.cmp(&b.name));
        Ok(result)
    }
}


impl RedbDatabase {
    pub fn open(path: &str) -> Result<Self, String> {
        let inner = Redb::create(path).map_err(|e| format!("cannot open {path}: {e}"))?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600))
                .map_err(|e| format!("cannot restrict {path}: {e}"))?;
        }
        // Materialize every table so read-only transactions always find them.
        let write = inner.begin_write().map_err(|e| e.to_string())?;
        {
            write.open_table(USERS).map_err(|e| e.to_string())?;
            write.open_table(USERS_BY_EMAIL).map_err(|e| e.to_string())?;
            write.open_table(TOKENS).map_err(|e| e.to_string())?;
            write.open_table(IDENTITIES).map_err(|e| e.to_string())?;
            write.open_table(TEAMS).map_err(|e| e.to_string())?;
            write.open_table(TEAMS_BY_NAME).map_err(|e| e.to_string())?;
            write.open_table(MEMBERS).map_err(|e| e.to_string())?;
            write.open_table(WRAPPED_KEYS).map_err(|e| e.to_string())?;
            write.open_table(SECRETS).map_err(|e| e.to_string())?;
            write.open_table(AUDIT).map_err(|e| e.to_string())?;
            write.open_table(NEXT_ID).map_err(|e| e.to_string())?;
            write.open_table(LOGIN_ATTEMPTS).map_err(|e| e.to_string())?;
        }
        write.commit().map_err(|e| e.to_string())?;
        Ok(Self {
            inner: Arc::new(inner),
        })
    }
    fn next_id(&self, write: &redb::WriteTransaction, table: &str) -> Result<u64, String> {
        let mut ids = write.open_table(NEXT_ID).map_err(|e| e.to_string())?;
        let id = ids
            .get(table)
            .map_err(|e| e.to_string())?
            .map(|value| value.value())
            .unwrap_or(1);
        ids.insert(table, id + 1).map_err(|e| e.to_string())?;
        Ok(id)
    }
    fn user_from(read: &redb::ReadTransaction, id: u64) -> Result<Option<User>, String> {
        let users = read.open_table(USERS).map_err(|e| e.to_string())?;
        let record = users
            .get(id)
            .map_err(|e| e.to_string())?
            .map(|value| value.value().to_string());
        drop(users);
        let Some(record) = record else {
            return Ok(None);
        };
        let record: UserRecord = serde_json::from_str(&record).map_err(|e| e.to_string())?;
        Ok(Some(User {
            id,
            email: record.email,
            password_hash: record.password_hash,
            role: record.role,
        }))
    }
}

pub trait Database: Send + Sync {
    fn create_user(&self, email: &str, password_hash: &str, role: &str) -> Result<u64, String>;
    fn user_by_email(&self, email: &str) -> Result<Option<User>, String>;
    fn set_identity(&self, user: u64, public_key: &[u8], fingerprint: &str) -> Result<(), String>;
    fn identity(&self, user: u64) -> Result<Option<(Vec<u8>, String)>, String>;
    fn create_token(&self, user: u64, token_hash: &str) -> Result<(), String>;
    fn delete_token(&self, token_hash: &str) -> Result<(), String>;
    fn user_by_token_hash(&self, token_hash: &str) -> Result<Option<User>, String>;
    fn touch_token(&self, _token_hash: &str) -> Result<(), String>;
    /// Failed logins recorded for `key` within `window` seconds.
    fn login_attempts(&self, key: &str, window: u64) -> Result<u32, String>;
    /// Records a failed login and returns the count in the window.
    fn record_login_attempt(&self, key: &str, window: u64) -> Result<u32, String>;
    /// Forgets the failed logins for `key`.
    fn clear_login_attempts(&self, key: &str) -> Result<(), String>;
    fn create_team(&self, name: &str, owner: u64) -> Result<u64, String>;
    fn team_id_by_name(&self, name: &str) -> Result<Option<u64>, String>;
    fn teams_for_user(&self, user: u64) -> Result<Vec<(u64, String, String)>, String>;
    fn member_role(&self, team: u64, user: u64) -> Result<Option<String>, String>;
    fn add_member(&self, team: u64, user: u64, role: &str) -> Result<(), String>;
    fn remove_member(&self, team: u64, user: u64) -> Result<(), String>;
    fn members(&self, team: u64) -> Result<Vec<Member>, String>;
    fn users(&self) -> Result<Vec<User>, String>;
    fn set_user_role(&self, user: u64, role: &str) -> Result<(), String>;
    fn teams(&self) -> Result<Vec<(u64, String)>, String>;
    fn audit(&self, actor: &str, action: &str, object: &str) -> Result<(), String>;
    fn audit_entries(&self, limit: usize) -> Result<Vec<AuditEntry>, String>;
    fn put_wrapped_key(
        &self,
        owner: &str,
        user: u64,
        key_type: &str,
        ciphertext: &[u8],
    ) -> Result<(), String>;
    fn wrapped_key(
        &self,
        owner: &str,
        user: u64,
        key_type: &str,
    ) -> Result<Option<Vec<u8>>, String>;
    #[allow(clippy::too_many_arguments)]
    fn put_secret(
        &self,
        owner: &str,
        name: &str,
        store: &str,
        kind: &str,
        content_type: &str,
        blob_key: &str,
    ) -> Result<u64, String>;
    fn secret(&self, owner: &str, name: &str) -> Result<Option<SecretMetadata>, String>;
    fn secrets(&self, owner: &str) -> Result<Vec<SecretMetadata>, String>;
}



#[cfg(test)]
mod tests {
    use super::*;

    fn database() -> (tempfile::TempDir, RedbDatabase) {
        let directory = tempfile::tempdir().unwrap();
        let database =
            RedbDatabase::open(directory.path().join("store.db").to_str().unwrap()).unwrap();
        (directory, database)
    }

    #[test]
    fn manages_users_and_tokens() {
        let (_directory, database) = database();
        let user = database.create_user("a@example.com", "hash", "user").unwrap();
        assert_eq!(database.user_by_email("a@example.com").unwrap().unwrap().id, user);

        database.create_token(user, "token-hash").unwrap();
        assert_eq!(database.user_by_token_hash("token-hash").unwrap().unwrap().id, user);
        assert!(database.user_by_token_hash("other").unwrap().is_none());
    }

    #[test]
    fn tokens_slide_with_use() {
        let (_directory, database) = database();
        let user = database.create_user("slide@example.com", "hash", "user").unwrap();
        let insert = |record: TokenRecord| {
            let write = database.inner.begin_write().unwrap();
            {
                let mut tokens = write.open_table(TOKENS).unwrap();
                let record = serde_json::to_string(&record).unwrap();
                tokens.insert("token", record.as_str()).unwrap();
            }
            write.commit().unwrap();
        };

        // Created long ago but used recently: still valid.
        insert(TokenRecord {
            user,
            created_at: now() - TOKEN_LIFETIME - 10,
            last_used_at: now() - 10,
        });
        assert!(database.user_by_token_hash("token").unwrap().is_some());

        // Unused for longer than the lifetime: expired.
        insert(TokenRecord {
            user,
            created_at: now() - TOKEN_LIFETIME - 10,
            last_used_at: now() - TOKEN_LIFETIME - 10,
        });
        assert!(database.user_by_token_hash("token").unwrap().is_none());

        // Touching an old token moves its expiry.
        insert(TokenRecord {
            user,
            created_at: now() - TOKEN_LIFETIME - 10,
            last_used_at: now() - TOKEN_TOUCH_INTERVAL - 10,
        });
        database.touch_token("token").unwrap();
        assert!(database.user_by_token_hash("token").unwrap().is_some());
    }

    #[test]
    fn counts_login_attempts() {
        let (_directory, database) = database();
        assert_eq!(database.login_attempts("key", 60).unwrap(), 0);
        assert_eq!(database.record_login_attempt("key", 60).unwrap(), 1);
        assert_eq!(database.record_login_attempt("key", 60).unwrap(), 2);
        assert_eq!(database.login_attempts("key", 60).unwrap(), 2);
        database.clear_login_attempts("key").unwrap();
        assert_eq!(database.login_attempts("key", 60).unwrap(), 0);

        // An entry outside the window counts as zero and restarts.
        let write = database.inner.begin_write().unwrap();
        {
            let mut attempts = write.open_table(LOGIN_ATTEMPTS).unwrap();
            let old = serde_json::to_string(&LoginAttempts {
                count: 9,
                started_at: now() - 120,
            })
            .unwrap();
            attempts.insert("old", old.as_str()).unwrap();
        }
        write.commit().unwrap();
        assert_eq!(database.login_attempts("old", 60).unwrap(), 0);
        assert_eq!(database.record_login_attempt("old", 60).unwrap(), 1);
    }

    #[test]
    fn chains_audit_entries() {
        let (_directory, database) = database();
        database.audit("a@example.com", "login", "api").unwrap();
        database.audit("a@example.com", "put", "secret:x").unwrap();
        database.audit("a@example.com", "logout", "api").unwrap();

        let entries = database.audit_entries(10).unwrap();
        assert_eq!(entries.len(), 3);
        assert_eq!(entries[0].action, "logout");
        assert_eq!(entries[0].previous, entries[1].hash);
        verify_audit(&entries).unwrap();

        let mut tampered = entries.clone();
        tampered[0].object = "changed".to_string();
        assert!(verify_audit(&tampered).is_err());

        let mut tampered = entries.clone();
        tampered[1].hash = "00".to_string();
        assert!(verify_audit(&tampered).is_err());

        // A legacy (unchained) prefix is accepted as the end of the chain.
        let mut legacy = entries.clone();
        for entry in &mut legacy {
            entry.hash = String::new();
            entry.previous = String::new();
        }
        verify_audit(&legacy).unwrap();
    }

    #[test]
    fn manages_teams_and_members() {
        let (_directory, database) = database();
        let admin = database.create_user("admin@example.com", "hash", "user").unwrap();
        let member = database.create_user("member@example.com", "hash", "user").unwrap();
        let team = database.create_team("team", admin).unwrap();

        assert_eq!(database.member_role(team, admin).unwrap().unwrap(), "admin");
        database.add_member(team, member, "member").unwrap();
        assert_eq!(database.members(team).unwrap().len(), 2);
        assert_eq!(database.teams_for_user(member).unwrap().len(), 1);

        database
            .put_wrapped_key(&format!("team:{team}"), member, "team", b"wrapped")
            .unwrap();
        assert_eq!(
            database
                .wrapped_key(&format!("team:{team}"), member, "team")
                .unwrap(),
            Some(b"wrapped".to_vec())
        );
        database.remove_member(team, member).unwrap();
        assert!(database.member_role(team, member).unwrap().is_none());
        assert!(database
            .wrapped_key(&format!("team:{team}"), member, "team")
            .unwrap()
            .is_none());
    }

    #[test]
    fn versions_secrets() {
        let (_directory, database) = database();
        assert_eq!(
            database
                .put_secret("team:1", "apple", "apple", "certificate", "application/pkcs12", "blob/1")
                .unwrap(),
            1
        );
        assert_eq!(
            database
                .put_secret("team:1", "apple", "apple", "certificate", "application/pkcs12", "blob/2")
                .unwrap(),
            2
        );
        let secret = database.secret("team:1", "apple").unwrap().unwrap();
        assert_eq!(secret.version, 2);
        assert_eq!(secret.blob_key, "blob/2");
        assert_eq!(database.secrets("team:1").unwrap().len(), 1);
    }
}
