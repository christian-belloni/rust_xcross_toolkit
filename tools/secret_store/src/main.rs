//! Secret store server: hosts the zero-knowledge secrets API and dashboards.

mod api;
mod auth;
mod config;
mod db;
mod postgres_backend;
mod s3;
mod storage;
mod web;

use std::collections::HashMap;
use std::env;
use std::fs;
use std::path::Path;
use std::process::ExitCode;

use std::sync::Arc;

use config::Config;
use db::{Database, RedbDatabase};
use postgres_backend::PostgresDatabase;
use s3::S3Store;
use storage::{BlobStore, FilesystemStore};

fn database(url: &str) -> Result<Arc<dyn Database>, String> {
    if url.starts_with("postgres://") || url.starts_with("postgresql://") {
        Ok(Arc::new(PostgresDatabase::connect(url)?))
    } else {
        Ok(Arc::new(RedbDatabase::open(url)?))
    }
}

fn storage(url: &str) -> Result<Arc<dyn BlobStore>, String> {
    if url.starts_with("s3://") {
        Ok(Arc::new(S3Store::from_url(url)?))
    } else {
        Ok(Arc::new(FilesystemStore::new(url)?))
    }
}

const USAGE: &str = "\
usage:
  secret_store serve --config <config.json>
  secret_store create-user --config <config.json> --email <email>
      [--role user|super_admin]
      [--password-env <name> | --password-path <file>]
  secret_store create-admin ...  (create-user with --role super_admin)
  secret_store verify-audit --config <config.json> [--limit <entries>]";

fn password(options: &HashMap<String, String>) -> Result<String, String> {
    if let Some(path) = options.get("--password-path") {
        return fs::read_to_string(path)
            .map(|password| password.trim_end().to_string())
            .map_err(|e| format!("cannot read {path}: {e}"));
    }
    if let Some(name) = options.get("--password-env") {
        return env::var(name).map_err(|_| format!("environment variable {name} is not set"));
    }
    env::var("SECRET_STORE_PASSWORD")
        .map_err(|_| "set --password-env, --password-path or SECRET_STORE_PASSWORD".to_string())
}

fn serve(config: Config) -> Result<(), String> {
    let database = database(&config.database)?;
    let storage = storage(&config.storage)?;
    let state = api::AppState {
        database,
        storage,
        config: config.clone(),
    };
    // Secrets are small; cap request bodies to keep the server bounded.
    let app = api::router()
        .merge(web::routes())
        .layer(axum::extract::DefaultBodyLimit::max(16 * 1024 * 1024))
        .with_state(state);

    let runtime = tokio::runtime::Runtime::new().map_err(|e| e.to_string())?;
    runtime.block_on(async {
        let listener = tokio::net::TcpListener::bind(&config.listen)
            .await
            .map_err(|e| format!("cannot listen on {}: {e}", config.listen))?;
        println!("Secret store listening on http://{}", config.listen);
        axum::serve(
            listener,
            app.into_make_service_with_connect_info::<std::net::SocketAddr>(),
        )
        .await
        .map_err(|e| e.to_string())
    })
}

fn run(argv: &[String]) -> Result<(), String> {
    let command = &argv[0];
    let mut options = HashMap::new();
    let mut index = 1;
    while index < argv.len() {
        let flag = &argv[index];
        let value = argv
            .get(index + 1)
            .ok_or_else(|| format!("{flag} needs a value"))?;
        options.insert(flag.clone(), value.clone());
        index += 2;
    }

    let config_path = options
        .get("--config")
        .ok_or_else(|| "--config is required".to_string())?;
    let config = Config::load(Path::new(config_path))?;

    match command.as_str() {
        "serve" => serve(config),
        "verify-audit" => {
            let limit = match options.get("--limit") {
                Some(limit) => limit
                    .parse()
                    .map_err(|_| format!("invalid --limit: {limit}"))?,
                None => 100_000,
            };
            let database = database(&config.database)?;
            let entries = database.audit_entries(limit)?;
            db::verify_audit(&entries)?;
            println!("Audit chain OK ({} entries checked)", entries.len());
            Ok(())
        }
        "create-user" | "create-admin" => {
            let email = options
                .get("--email")
                .ok_or_else(|| "--email is required".to_string())?;
            let role = if command == "create-admin" {
                "super_admin".to_string()
            } else {
                options.get("--role").cloned().unwrap_or_else(|| "user".to_string())
            };
            if !matches!(role.as_str(), "user" | "super_admin") {
                return Err("--role must be user or super_admin".to_string());
            }
            let database = database(&config.database)?;
            if database.user_by_email(email)?.is_some() {
                return Err(format!("{email} already exists"));
            }
            let hash = auth::hash_password(&password(&options)?)?;
            database.create_user(email, &hash, &role)?;
            println!("Created {role} {email}");
            Ok(())
        }
        other => Err(format!("unknown subcommand: {other}")),
    }
}

fn main() -> ExitCode {
    let argv: Vec<String> = env::args().skip(1).collect();
    if argv.is_empty() || argv.iter().any(|arg| arg == "--help" || arg == "-h") {
        println!("{USAGE}");
        return if argv.is_empty() {
            ExitCode::FAILURE
        } else {
            ExitCode::SUCCESS
        };
    }
    match run(&argv) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("error: {message}");
            ExitCode::FAILURE
        }
    }
}
