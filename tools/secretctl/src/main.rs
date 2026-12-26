//! Client for the secret store: identity, envelopes and server flows.

mod appstore;
mod client;
mod credentials;
mod crypto;
mod signing;
mod tls;

use std::env;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::SystemTime;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use serde_json::json;

use client::Client;
use credentials::{Credentials, StoreMode};

const USAGE: &str = "\
usage:
  secretctl keygen --output <identity.key> [--password-env <name> | --password-path <file>]
  secretctl pubkey [--key <identity.key>] [--output <public.key>] [password]
  secretctl wrap --recipient <public.key> --input <file> --output <envelope>
  secretctl unwrap --key <identity.key> --input <envelope> --output <file> [password]
  secretctl publish-key
  secretctl login --server <url> --email <email> [password] [--credentials <file>]
  secretctl logout [--credentials <file>]
  secretctl team create --team <name>
  secretctl team invite --team <name> --email <email> [--role member|admin]
  secretctl team grant --team <name> --email <email> [--fingerprint <fp>] [--yes]
  secretctl team rotate --team <name>
  secretctl team fingerprint --team <name>
  secretctl team remove --team <name> --email <email> [--yes]
  secretctl put --team <name> --secret <name> --input <file>
      [--store <store>] [--kind <kind>] [--content-type <type>]
  secretctl get --team <name> --secret <name> --output <file>
  secretctl list --team <name>
  secretctl apple csr --output <csr.pem> [--key-output <key.pem>] [--common-name <name>]
  secretctl apple self-signed --output <cert.pem> [--key-output <key.pem>] [--common-name <name>]
  secretctl apple issue --team <name> --type developer-id-application|developer-id-installer
      [--asc-key <p8>] [--key-id <id>] [--issuer <id>] [--yes]
  secretctl apple certificate --type <TYPE> --output <cert.der>
      [--asc-key <p8>] [--key-id <id>] [--issuer <id>]
  secretctl apple profile --bundle-id <id>
      --kind app-store|development|ad-hoc|mac-app-store|mac-development|mac-direct
      [--output <profile>] [--team <name>]
      [--devices <file> | --all-devices]
      [--asc-key <p8>] [--key-id <id>] [--issuer <id>] [--yes] [--no-create]
  secretctl apple import --team <name> --input <profile>
  secretctl apple show --team <name>
  secretctl export --team <name> --output-dir <dir> [--prefix <path>]

Global options: [--key <identity.key>] [--credentials <file>]
                [--password-env <name> | --password-path <file>]
                [--team-key-fingerprint <fp>]";

#[derive(Default)]
struct Args {
    command: String,
    subcommand: String,
    output: String,
    password_env: String,
    password_path: String,
    key: String,
    credentials: String,
    server: String,
    email: String,
    team: String,
    secret: String,
    input: String,
    recipient: String,
    role: String,
    store: String,
    kind: String,
    content_type: String,
    output_dir: String,
    prefix: String,
    key_output: String,
    common_name: String,
    asc_key: String,
    key_id: String,
    issuer: String,
    certificate_type: String,
    bundle_id: String,
    devices: String,
    all_devices: bool,
    fingerprint: String,
    team_key_fingerprint: String,
    yes: bool,
    no_create: bool,
}

fn parse_args(argv: &[String]) -> Result<Args, String> {
    let mut args = Args {
        password_env: "SECRETCTL_PASSWORD".to_string(),
        role: "member".to_string(),
        store: String::new(),
        kind: "generic".to_string(),
        content_type: "application/octet-stream".to_string(),
        ..Default::default()
    };
    let mut positionals = Vec::new();
    let mut index = 0;
    while index < argv.len() {
        let argument = &argv[index];
        if argument == "--yes" {
            args.yes = true;
            index += 1;
        } else if argument == "--no-create" {
            args.no_create = true;
            index += 1;
        } else if argument == "--all-devices" {
            args.all_devices = true;
            index += 1;
        } else if let Some(flag) = argument.strip_prefix("--") {
            let value = argv
                .get(index + 1)
                .ok_or_else(|| format!("--{flag} needs a value"))?;
            match flag {
                "output" => args.output = value.clone(),
                "password-env" => args.password_env = value.clone(),
                "password-path" => args.password_path = value.clone(),
                "key" => args.key = value.clone(),
                "credentials" => args.credentials = value.clone(),
                "server" => args.server = value.clone(),
                "email" => args.email = value.clone(),
                "team" => args.team = value.clone(),
                "secret" => args.secret = value.clone(),
                "input" => args.input = value.clone(),
                "recipient" => args.recipient = value.clone(),
                "role" => args.role = value.clone(),
                "store" => args.store = value.clone(),
                "kind" => args.kind = value.clone(),
                "content-type" => args.content_type = value.clone(),
                "output-dir" => args.output_dir = value.clone(),
                "prefix" => args.prefix = value.clone(),
                "key-output" => args.key_output = value.clone(),
                "common-name" => args.common_name = value.clone(),
                "asc-key" => args.asc_key = value.clone(),
                "key-id" => args.key_id = value.clone(),
                "issuer" => args.issuer = value.clone(),
                "type" => args.certificate_type = value.clone(),
                "bundle-id" => args.bundle_id = value.clone(),
                "devices" => args.devices = value.clone(),
                "fingerprint" => args.fingerprint = value.clone(),
                "team-key-fingerprint" => args.team_key_fingerprint = value.clone(),
                other => return Err(format!("unknown argument: --{other}")),
            }
            index += 2;
        } else {
            positionals.push(argument.clone());
            index += 1;
        }
    }
    args.command = positionals.first().cloned().unwrap_or_default();
    args.subcommand = positionals.get(1).cloned().unwrap_or_default();
    if args.command.is_empty() {
        return Err("a subcommand is required".to_string());
    }
    Ok(args)
}

/// Team names end up in URL paths, so keep them simple.
fn check_name(value: &str, what: &str) -> Result<(), String> {
    if value.is_empty()
        || !value
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
    {
        return Err(format!(
            "{what} must be non-empty and use only letters, digits, '.', '_' or '-'"
        ));
    }
    Ok(())
}

/// Secret names may be hierarchical ("apple/profiles/<team>/<bundle>/..."),
/// one segment per path component.
fn check_secret_name(value: &str) -> Result<(), String> {
    let valid = !value.is_empty()
        && !value.starts_with('/')
        && !value.ends_with('/')
        && value.split('/').all(|segment| {
            !segment.is_empty()
                && segment != "."
                && segment != ".."
                && segment
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
        });
    if valid {
        Ok(())
    } else {
        Err("the secret name must be '/'-separated segments of letters, digits, '.', '_' or '-'".to_string())
    }
}

/// The store a secret belongs to, from its conventional top-level directory.
fn inferred_store(name: &str) -> String {
    let first = name.split('/').next().unwrap_or("");
    if ["apple", "android", "microsoft", "play", "generic"].contains(&first) {
        first.to_string()
    } else {
        "generic".to_string()
    }
}

/// Joins a server-provided secret name under a directory, refusing escapes.
fn safe_join(root: &Path, name: &str) -> Result<PathBuf, String> {
    check_secret_name(name)?;
    Ok(root.join(name))
}

fn home() -> PathBuf {
    env::var_os("HOME").map(PathBuf::from).unwrap_or_default()
}

fn identity_path(args: &Args) -> PathBuf {
    if args.key.is_empty() {
        home().join(".config/secretctl/identity.key")
    } else {
        PathBuf::from(&args.key)
    }
}

fn credentials_path(args: &Args) -> PathBuf {
    if args.credentials.is_empty() {
        home().join(".config/secretctl/credentials.json")
    } else {
        PathBuf::from(&args.credentials)
    }
}

fn password(args: &Args) -> Result<Vec<u8>, String> {
    if !args.password_path.is_empty() {
        return fs::read(&args.password_path)
            .map_err(|e| format!("cannot read {}: {e}", args.password_path));
    }
    if args.password_env.is_empty() {
        return Err("--password-env or --password-path is required".to_string());
    }
    match env::var(&args.password_env) {
        Ok(value) => Ok(value.into_bytes()),
        Err(_) => Err(format!(
            "environment variable {} is not set",
            args.password_env
        )),
    }
}

fn password_string(args: &Args) -> Result<String, String> {
    String::from_utf8(password(args)?).map_err(|_| "the password is not UTF-8".to_string())
}

fn load_identity(args: &Args) -> Result<crypto::Identity, String> {
    crypto::Identity::load(&identity_path(args), &password(args)?)
}

fn credential_mode(args: &Args) -> Result<StoreMode, String> {
    StoreMode::resolve(!args.credentials.is_empty())
}

fn credentials(args: &Args) -> Result<Credentials, String> {
    Credentials::load(&credentials_path(args), credential_mode(args)?)
}

/// An App Store Connect client from `--asc-key` (or `$ASC_KEY_PATH`).
fn appstore_api(args: &Args) -> Result<appstore::Api, String> {
    let key_path = if args.asc_key.is_empty() {
        env::var("ASC_KEY_PATH")
            .map_err(|_| "set --asc-key or $ASC_KEY_PATH to the App Store Connect key".to_string())?
    } else {
        args.asc_key.clone()
    };
    let key = fs::read(&key_path).map_err(|e| format!("cannot read {key_path}: {e}"))?;
    appstore::Api::new(&args.issuer, &args.key_id, &key)
}

/// Asks before an App Store Connect mutation unless `--yes` was given.
fn confirm(prompt: &str, yes: bool) -> Result<(), String> {
    if yes {
        return Ok(());
    }
    print!("{prompt} [y/N] ");
    std::io::stdout().flush().map_err(|e| e.to_string())?;
    let mut line = String::new();
    std::io::stdin()
        .read_line(&mut line)
        .map_err(|e| e.to_string())?;
    if matches!(line.trim().to_ascii_lowercase().as_str(), "y" | "yes") {
        Ok(())
    } else {
        Err("aborted; pass --yes to skip the prompt".to_string())
    }
}

/// Makes sure the server knows this identity's public key.
fn ensure_identity(client: &Client, identity: &crypto::Identity) -> Result<(), String> {
    let public = identity.public_key();
    client.put(
        "/api/v1/keys",
        &json!({
            "public_key": STANDARD.encode(public.to_bytes()),
            "fingerprint": public.fingerprint(),
        }),
    )?;
    Ok(())
}

fn unwrap_team_key(
    args: &Args,
    client: &Client,
    identity: &crypto::Identity,
) -> Result<zeroize::Zeroizing<Vec<u8>>, String> {
    let team = &args.team;
    let response = client.get(&format!("/api/v1/teams/{team}/keys"))?;
    let ciphertext = response["ciphertext"]
        .as_str()
        .ok_or_else(|| format!("no team key for you in {team}; ask an admin to grant it"))?;
    let envelope = STANDARD
        .decode(ciphertext)
        .map_err(|e| format!("invalid wrapped key: {e}"))?;
    let key = crypto::unwrap(identity, &envelope)?;
    // The server could substitute another wrapped key; the fingerprint is
    // exchanged out of band.
    let expected = if args.team_key_fingerprint.is_empty() {
        env::var("SECRETCTL_TEAM_KEY_FINGERPRINT").unwrap_or_default()
    } else {
        args.team_key_fingerprint.clone()
    };
    if !expected.is_empty() {
        let actual = crypto::key_fingerprint(&key[..]);
        if actual != expected {
            return Err(format!(
                "team key fingerprint is {actual}, not {expected}; the wrapped key may have been substituted"
            ));
        }
    }
    Ok(key)
}

/// Encrypts secrets for the team and stores them on the server with one
/// team-key unwrap. Entries are (name, plaintext, kind, content type).
fn store_secrets(args: &Args, entries: &[(&str, &[u8], &str, &str)]) -> Result<(), String> {
    check_name(&args.team, "the team name")?;
    for (name, ..) in entries {
        check_secret_name(name)?;
    }
    let credentials = credentials(args)?;
    let client = credentials.client()?;
    let identity = load_identity(args)?;
    let team_key = unwrap_team_key(args, &client, &identity)?;
    for (name, plaintext, kind, content_type) in entries {
        let key = crypto::secret_key(&team_key, name);
        let ciphertext = crypto::encrypt(&key[..], plaintext)?;
        // Conventional names carry their store: android/... is Android.
        let store = if args.store.is_empty() {
            inferred_store(name)
        } else {
            args.store.clone()
        };
        let response = client.put(
            &format!("/api/v1/teams/{}/secrets/{}", args.team, name),
            &json!({
                "ciphertext": STANDARD.encode(ciphertext),
                "store": store,
                "kind": kind,
                "content_type": content_type,
            }),
        )?;
        println!("Wrote {} (version {})", name, response["version"]);
    }
    Ok(())
}

fn store_secret(
    args: &Args,
    name: &str,
    plaintext: &[u8],
    kind: &str,
    content_type: &str,
) -> Result<(), String> {
    store_secrets(args, &[(name, plaintext, kind, content_type)])
}

fn public_key_from(value: &str) -> Result<crypto::PublicKey, String> {
    let bytes = STANDARD
        .decode(value)
        .map_err(|e| format!("invalid public key: {e}"))?;
    crypto::PublicKey::from_bytes(&bytes)
}

/// Re-encrypts every team secret under a new team key and re-wraps it for
/// the members (except `exclude`, e.g. one being removed).
fn rotate_team_key(
    args: &Args,
    client: &Client,
    identity: &crypto::Identity,
    exclude: &str,
) -> Result<(), String> {
    let old_key = unwrap_team_key(args, client, identity)?;
    let listing = client.get(&format!("/api/v1/teams/{}/secrets", args.team))?;
    let mut secrets = Vec::new();
    for metadata in listing.as_array().into_iter().flatten() {
        let name = metadata["name"].as_str().unwrap_or("");
        let response = client.get(&format!("/api/v1/teams/{}/secrets/{}", args.team, name))?;
        let ciphertext = STANDARD
            .decode(response["ciphertext"].as_str().unwrap_or(""))
            .map_err(|e| e.to_string())?;
        secrets.push((
            name.to_string(),
            metadata.clone(),
            crypto::decrypt_secret(&old_key, name, &ciphertext)?,
        ));
    }

    // Stage the new key for every remaining member first: the current key
    // stays valid until the secrets are re-encrypted and the staged keys are
    // promoted, so a failure never loses data.
    let new_key = crypto::random_key();
    let members = client.get(&format!("/api/v1/teams/{}/members", args.team))?;
    let mut staged = Vec::new();
    for member in members.as_array().into_iter().flatten() {
        let Some(public) = member["public_key"].as_str() else {
            continue;
        };
        let email = member["email"].as_str().unwrap_or("").to_string();
        if email == exclude {
            continue;
        }
        let wrapped = crypto::wrap(&public_key_from(public)?, &new_key[..])?;
        client.put(
            &format!("/api/v1/teams/{}/keys/{}", args.team, email),
            &json!({
                "ciphertext": STANDARD.encode(&wrapped),
                "key_type": "team_next",
            }),
        )?;
        staged.push((email, wrapped));
    }

    for (name, metadata, plaintext) in &secrets {
        let key = crypto::secret_key(&new_key[..], name);
        let ciphertext = crypto::encrypt(&key[..], plaintext)?;
        client.put(
            &format!("/api/v1/teams/{}/secrets/{}", args.team, name),
            &json!({
                "ciphertext": STANDARD.encode(ciphertext),
                "store": metadata["store"],
                "kind": metadata["kind"],
                "content_type": metadata["content_type"],
            }),
        )?;
    }

    for (email, wrapped) in &staged {
        client.put(
            &format!("/api/v1/teams/{}/keys/{}", args.team, email),
            &json!({ "ciphertext": STANDARD.encode(wrapped) }),
        )?;
    }
    println!(
        "Rotated the team key of {} ({} secrets re-encrypted)",
        args.team,
        secrets.len()
    );
    println!("Team key fingerprint: {}", crypto::key_fingerprint(&new_key[..]));
    Ok(())
}

fn run(args: &Args) -> Result<(), String> {
    match args.command.as_str() {
        "keygen" => {
            let identity = crypto::Identity::generate();
            let path = if args.output.is_empty() {
                identity_path(args)
            } else {
                PathBuf::from(&args.output)
            };
            identity.save(&path, &password(args)?)?;
            println!("Wrote identity to {}", path.display());
            println!("Fingerprint: {}", identity.public_key().fingerprint());
            Ok(())
        }
        "pubkey" => {
            let identity = load_identity(args)?;
            let public = identity.public_key();
            if !args.output.is_empty() {
                fs::write(&args.output, public.to_bytes())
                    .map_err(|e| format!("cannot write {}: {e}", args.output))?;
                println!("Wrote public key to {}", args.output);
            } else {
                println!("{}", STANDARD.encode(public.to_bytes()));
            }
            println!("Fingerprint: {}", public.fingerprint());
            Ok(())
        }
        "wrap" => {
            let recipient =
                crypto::PublicKey::from_bytes(&fs::read(&args.recipient).map_err(|e| {
                    format!("cannot read {}: {e}", args.recipient)
                })?)?;
            let key = fs::read(&args.input).map_err(|e| format!("cannot read {}: {e}", args.input))?;
            let envelope = crypto::wrap(&recipient, &key)?;
            fs::write(&args.output, envelope)
                .map_err(|e| format!("cannot write {}: {e}", args.output))
        }
        "unwrap" => {
            let identity = load_identity(args)?;
            let envelope = fs::read(&args.input)
                .map_err(|e| format!("cannot read {}: {e}", args.input))?;
            let key = crypto::unwrap(&identity, &envelope)?;
            fs::write(&args.output, &*key)
                .map_err(|e| format!("cannot write {}: {e}", args.output))
        }
        "publish-key" => {
            let credentials = credentials(args)?;
            let identity = load_identity(args)?;
            ensure_identity(&credentials.client()?, &identity)?;
            println!(
                "Published {} ({})",
                credentials.email,
                identity.public_key().fingerprint()
            );
            Ok(())
        }
        "login" => {
            if args.server.is_empty() {
                return Err("--server is required".to_string());
            }
            let client = Client::new(&args.server, "")?;
            let response = client.post(
                "/api/v1/auth/login",
                &json!({ "email": args.email, "password": password_string(args)? }),
            )?;
            let token = response["token"]
                .as_str()
                .ok_or_else(|| "the server returned no token".to_string())?;
            Credentials {
                server: args.server.trim_end_matches('/').to_string(),
                token: token.to_string(),
                email: args.email.clone(),
            }
            .save(&credentials_path(args), credential_mode(args)?)?;
            println!("Logged in as {} on {}", args.email, args.server);
            Ok(())
        }
        "logout" => {
            Credentials::delete(&credentials_path(args), credential_mode(args)?)?;
            println!("Logged out");
            Ok(())
        }
        "team" => {
            check_name(&args.team, "the team name")?;
            let credentials = credentials(args)?;
            let client = credentials.client()?;
            let identity = load_identity(args)?;
            match args.subcommand.as_str() {
                "create" => {
                    ensure_identity(&client, &identity)?;
                    client.post("/api/v1/teams", &json!({ "name": args.team }))?;
                    let key = crypto::random_key();
                    let wrapped = crypto::wrap(&identity.public_key(), &key[..])?;
                    client.put(
                        &format!("/api/v1/teams/{}/keys/{}", args.team, credentials.email),
                        &json!({ "ciphertext": STANDARD.encode(wrapped) }),
                    )?;
                    println!("Created team {} with a new team key", args.team);
                    println!("Team key fingerprint: {}", crypto::key_fingerprint(&key[..]));
                    Ok(())
                }
                "invite" => {
                    client.post(
                        &format!("/api/v1/teams/{}/members", args.team),
                        &json!({ "email": args.email, "role": args.role }),
                    )?;
                    println!(
                        "Added {} to {}; grant the team key with `secretctl team grant --team {} --email {}`",
                        args.email, args.team, args.team, args.email
                    );
                    Ok(())
                }
                "grant" => {
                    let team_key = unwrap_team_key(args, &client, &identity)?;
                    let members = client.get(&format!("/api/v1/teams/{}/members", args.team))?;
                    let member = members
                        .as_array()
                        .and_then(|members| {
                            members.iter().find(|member| member["email"] == args.email.as_str())
                        })
                        .ok_or_else(|| format!("{} is not a member of {}", args.email, args.team))?;
                    let public = member["public_key"]
                        .as_str()
                        .ok_or_else(|| format!("{} has not uploaded a public key", args.email))?;
                    let recipient = public_key_from(public)?;
                    let fingerprint = recipient.fingerprint();
                    if !args.fingerprint.is_empty() {
                        if args.fingerprint != fingerprint {
                            return Err(format!(
                                "{}'s key fingerprint is {fingerprint}, not {}",
                                args.email, args.fingerprint
                            ));
                        }
                    } else {
                        confirm(
                            &format!(
                                "Grant the team key of {} to {} (key {fingerprint})?",
                                args.team, args.email
                            ),
                            args.yes,
                        )?;
                    }
                    let wrapped = crypto::wrap(&recipient, &team_key)?;
                    client.put(
                        &format!("/api/v1/teams/{}/keys/{}", args.team, args.email),
                        &json!({ "ciphertext": STANDARD.encode(wrapped) }),
                    )?;
                    println!("Granted the team key of {} to {}", args.team, args.email);
                    println!(
                        "Team key fingerprint: {}",
                        crypto::key_fingerprint(&team_key)
                    );
                    Ok(())
                }
                "fingerprint" => {
                    let team_key = unwrap_team_key(args, &client, &identity)?;
                    println!("{}", crypto::key_fingerprint(&team_key));
                    Ok(())
                }
                "rotate" => rotate_team_key(args, &client, &identity, ""),
                "remove" => {
                    if args.email.is_empty() {
                        return Err("--email is required".to_string());
                    }
                    confirm(
                        &format!(
                            "Remove {} from {} and rotate the team key?",
                            args.email, args.team
                        ),
                        args.yes,
                    )?;
                    // Rotate without the removed member, then delete them: if
                    // the deletion fails they still cannot read the new secrets.
                    rotate_team_key(args, &client, &identity, &args.email)?;
                    client.delete(&format!(
                        "/api/v1/teams/{}/members/{}",
                        args.team, args.email
                    ))?;
                    println!("Removed {} from {}", args.email, args.team);
                    Ok(())
                }
                other => Err(format!("unknown team subcommand: {other}")),
            }
        }
        "put" => {
            let plaintext =
                fs::read(&args.input).map_err(|e| format!("cannot read {}: {e}", args.input))?;
            store_secret(args, &args.secret, &plaintext, &args.kind, &args.content_type)
        }
        "get" => {
            check_name(&args.team, "the team name")?;
            check_secret_name(&args.secret)?;
            let credentials = credentials(args)?;
            let client = credentials.client()?;
            let identity = load_identity(args)?;
            let team_key = unwrap_team_key(args, &client, &identity)?;
            let response =
                client.get(&format!("/api/v1/teams/{}/secrets/{}", args.team, args.secret))?;
            let ciphertext = STANDARD
                .decode(response["ciphertext"].as_str().unwrap_or(""))
                .map_err(|e| e.to_string())?;
            let plaintext = crypto::decrypt_secret(&team_key, &args.secret, &ciphertext)?;
            fs::write(&args.output, &*plaintext)
                .map_err(|e| format!("cannot write {}: {e}", args.output))?;
            println!("Wrote {} to {}", args.secret, args.output);
            Ok(())
        }
        "list" => {
            check_name(&args.team, "the team name")?;
            let credentials = credentials(args)?;
            let client = credentials.client()?;
            let listing = client.get(&format!("/api/v1/teams/{}/secrets", args.team))?;
            for metadata in listing.as_array().into_iter().flatten() {
                println!(
                    "{} ({}, {}, v{})",
                    metadata["name"].as_str().unwrap_or(""),
                    metadata["store"].as_str().unwrap_or(""),
                    metadata["kind"].as_str().unwrap_or(""),
                    metadata["version"],
                );
            }
            Ok(())
        }
        "apple" => {
            let common_name = if args.common_name.is_empty() {
                "rust_xcross_toolkit".to_string()
            } else {
                args.common_name.clone()
            };
            let key_output = if args.key_output.is_empty() {
                args.output.clone() + ".key"
            } else {
                args.key_output.clone()
            };
            match args.subcommand.as_str() {
                "csr" => {
                    let (key, csr) = signing::certificate_request(&common_name)?;
                    fs::write(&key_output, &*key)
                        .map_err(|e| format!("cannot write {key_output}: {e}"))?;
                    fs::write(&args.output, csr)
                        .map_err(|e| format!("cannot write {}: {e}", args.output))?;
                    println!("Wrote {} and {}", args.output, key_output);
                    Ok(())
                }
                "certificate" => {
                    let api = appstore_api(args)?;
                    let entries = api.certificates(&args.certificate_type)?;
                    let newest = entries
                        .iter()
                        .max_by_key(|entry| entry["expiration"].as_str().unwrap_or(""))
                        .ok_or_else(|| "no matching certificate in the App Store Connect account".to_string())?;
                    let id = newest["id"].as_str().unwrap_or("");
                    let content = api.certificate_content(id)?;
                    let bytes = STANDARD
                        .decode(content)
                        .map_err(|e| format!("invalid content: {e}"))?;
                    fs::write(&args.output, bytes)
                        .map_err(|e| format!("cannot write {}: {e}", args.output))?;
                    println!(
                        "Wrote {} ({}, expires {}) to {}",
                        newest["name"].as_str().unwrap_or(""),
                        id,
                        newest["expiration"].as_str().unwrap_or(""),
                        args.output
                    );
                    Ok(())
                }
                "issue" => {
                    let apple_type = match args.certificate_type.as_str() {
                        "developer-id-application" => "DEVELOPER_ID_APPLICATION",
                        "developer-id-installer" => "DEVELOPER_ID_INSTALLER",
                        other => return Err(format!(
                            "unknown --type {other}; use developer-id-application or developer-id-installer"
                        )),
                    };
                    if args.team.is_empty() {
                        return Err("--team is required".to_string());
                    }
                    let (key, csr) = signing::certificate_request(&common_name)?;
                    confirm(
                        &format!("Create a {apple_type} certificate and store it in {}?", args.team),
                        args.yes,
                    )?;
                    let api = appstore_api(args)?;
                    let content = api.create_certificate(apple_type, &signing::csr_content(&csr)?)?;
                    let certificate = signing::certificate_pem(&content)?;
                    let password = signing::random_password();
                    let bundle = signing::pkcs12(key.as_str(), &certificate, password.as_str())?;
                    let base = format!("apple/{}", args.certificate_type);
                    store_secret(
                        args,
                        &format!("{base}.p12"),
                        &bundle,
                        "p12",
                        "application/x-pkcs12",
                    )?;
                    store_secret(
                        args,
                        &format!("{base}.password"),
                        password.as_bytes(),
                        "password",
                        "text/plain",
                    )?;
                    Ok(())
                }
                "profile" => {
                    if args.bundle_id.is_empty() {
                        return Err("--bundle-id is required".to_string());
                    }
                    let profile_type = appstore::profile_type(&args.kind).ok_or_else(|| {
                        "--kind must be one of app-store, development, ad-hoc, mac-app-store, mac-development or mac-direct".to_string()
                    })?;
                    if args.output.is_empty() && args.team.is_empty() {
                        return Err("--output or --team is required".to_string());
                    }
                    let api = appstore_api(args)?;
                    let existing = api.profiles(&args.bundle_id, &args.kind)?;
                    let content = match existing
                        .iter()
                        .max_by_key(|entry| entry["expiration"].as_str().unwrap_or(""))
                    {
                        Some(entry) => {
                            let id = entry["id"].as_str().unwrap_or("");
                            println!(
                                "Using {} ({}, expires {})",
                                entry["name"].as_str().unwrap_or(""),
                                id,
                                entry["expiration"].as_str().unwrap_or("")
                            );
                            api.profile_content(id)?
                        }
                        None if args.no_create => {
                            return Err(format!(
                                "no {profile_type} profile for {} exists",
                                args.bundle_id
                            ));
                        }
                        None => {
                            confirm(
                                &format!(
                                    "Create a {profile_type} profile for {}?",
                                    args.bundle_id
                                ),
                                args.yes,
                            )?;
                            let platform = appstore::profile_platform(&args.kind);
                            let bundle =
                                api.ensure_bundle_id(&args.bundle_id, platform)?;
                            let certificate_types =
                                appstore::profile_certificate_types(&args.kind);
                            let mut certificate_ids: Vec<String> = Vec::new();
                            for certificate_type in certificate_types {
                                for id in api
                                    .certificates(certificate_type)?
                                    .iter()
                                    .filter_map(|entry| entry["id"].as_str())
                                {
                                    if !certificate_ids.iter().any(|known| known == id) {
                                        certificate_ids.push(id.to_string());
                                    }
                                }
                            }
                            if certificate_ids.is_empty() {
                                return Err(format!(
                                    "no {} certificate in the account; create one first",
                                    certificate_types.join(" or ")
                                ));
                            }
                            let mut device_ids = Vec::new();
                            if appstore::profile_needs_devices(&args.kind) {
                                if args.all_devices && !args.devices.is_empty() {
                                    return Err(
                                        "pass either --devices or --all-devices, not both"
                                            .to_string(),
                                    );
                                }
                                if args.all_devices {
                                    // Every device already registered for the platform.
                                    device_ids = api.devices(platform)?;
                                    if device_ids.is_empty() {
                                        return Err(format!(
                                            "no {platform} device is registered in the account; register a device first"
                                        ));
                                    }
                                    println!(
                                        "Using all {} registered {platform} devices",
                                        device_ids.len()
                                    );
                                } else {
                                    if args.devices.is_empty() {
                                        return Err(
                                            "--devices <file> or --all-devices is required for development, ad-hoc and mac-development profiles"
                                                .to_string(),
                                        );
                                    }
                                    let text = fs::read_to_string(&args.devices).map_err(|e| {
                                        format!("cannot read {}: {e}", args.devices)
                                    })?;
                                    for udid in text
                                        .lines()
                                        .map(str::trim)
                                        .filter(|line| !line.is_empty() && !line.starts_with('#'))
                                    {
                                        device_ids.push(api.ensure_device(udid, platform)?);
                                    }
                                }
                            } else if args.all_devices {
                                return Err(
                                    "--all-devices only applies to development, ad-hoc and mac-development profiles"
                                        .to_string(),
                                );
                            }
                            api.create_profile(
                                &args.bundle_id,
                                profile_type,
                                &bundle,
                                &certificate_ids,
                                &device_ids,
                            )?
                        }
                    };
                    let bytes = STANDARD
                        .decode(content)
                        .map_err(|e| format!("invalid profile content: {e}"))?;
                    let info = apple_profile::Profile::inspect(&bytes, SystemTime::now())?;
                    if info.bundle_id != args.bundle_id {
                        return Err(format!(
                            "{} is for {}, not {}",
                            info.name, info.bundle_id, args.bundle_id
                        ));
                    }
                    if info.kind != args.kind {
                        return Err(format!(
                            "{} is a {} profile, not {}",
                            info.name, info.kind, args.kind
                        ));
                    }
                    if !args.output.is_empty() {
                        fs::write(&args.output, &bytes)
                            .map_err(|e| format!("cannot write {}: {e}", args.output))?;
                        println!("Wrote {} to {}", info.name, args.output);
                    }
                    if !args.team.is_empty() {
                        let base = format!(
                            "apple/profiles/{}/{}/{}",
                            info.team_id, info.bundle_id, info.kind
                        );
                        let metadata = serde_json::to_string_pretty(&info.metadata(&[]))
                            .map_err(|e| format!("cannot write metadata: {e}"))?
                            + "\n";
                        store_secrets(
                            args,
                            &[
                                (
                                    &format!("{base}{}", apple_profile::extension(&info.kind)),
                                    &bytes,
                                    "mobileprovision",
                                    "application/octet-stream",
                                ),
                                (
                                    &format!("{base}.metadata.json"),
                                    metadata.as_bytes(),
                                    "metadata",
                                    "application/json",
                                ),
                            ],
                        )?;
                    }
                    Ok(())
                }
                "import" => {
                    if args.input.is_empty() {
                        return Err("--input is required".to_string());
                    }
                    let data = fs::read(&args.input)
                        .map_err(|e| format!("cannot read {}: {e}", args.input))?;
                    let info = apple_profile::Profile::inspect(&data, SystemTime::now())?;
                    if !args.bundle_id.is_empty() && args.bundle_id != info.bundle_id {
                        return Err(format!(
                            "{} is for {}, not {}",
                            info.name, info.bundle_id, args.bundle_id
                        ));
                    }
                    let base = format!(
                        "apple/profiles/{}/{}/{}",
                        info.team_id, info.bundle_id, info.kind
                    );
                    let metadata = serde_json::to_string_pretty(&info.metadata(&[]))
                        .map_err(|e| format!("cannot write metadata: {e}"))?
                        + "\n";
                    store_secrets(
                        args,
                        &[
                            (
                                &format!("{base}{}", apple_profile::extension(&info.kind)),
                                &data,
                                "mobileprovision",
                                "application/octet-stream",
                            ),
                            (
                                &format!("{base}.metadata.json"),
                                metadata.as_bytes(),
                                "metadata",
                                "application/json",
                            ),
                        ],
                    )?;
                    println!(
                        "Imported {} (team {}, bundle {}, kind {})",
                        info.name, info.team_id, info.bundle_id, info.kind
                    );
                    Ok(())
                }
                "show" => {
                    let credentials = credentials(args)?;
                    let client = credentials.client()?;
                    let listing = client.get(&format!("/api/v1/teams/{}/secrets", args.team))?;
                    for metadata in listing.as_array().into_iter().flatten() {
                        let name = metadata["name"].as_str().unwrap_or("");
                        if name.starts_with("apple/") {
                            println!(
                                "{:40} {:10} v{}",
                                name,
                                metadata["kind"].as_str().unwrap_or(""),
                                metadata["version"],
                            );
                        }
                    }
                    Ok(())
                }
                "self-signed" => {
                    let (key, certificate) = signing::self_signed(&common_name)?;
                    fs::write(&key_output, &*key)
                        .map_err(|e| format!("cannot write {key_output}: {e}"))?;
                    fs::write(&args.output, certificate)
                        .map_err(|e| format!("cannot write {}: {e}", args.output))?;
                    println!("Wrote {} and {}", args.output, key_output);
                    Ok(())
                }
                other => Err(format!("unknown apple subcommand: {other}")),
            }
        }
        "export" => {
            check_name(&args.team, "the team name")?;
            if args.output_dir.is_empty() {
                return Err("--output-dir is required".to_string());
            }
            let credentials = credentials(args)?;
            let client = credentials.client()?;
            let identity = load_identity(args)?;
            // One team-key unwrap for every secret.
            let team_key = unwrap_team_key(args, &client, &identity)?;
            let listing = client.get(&format!("/api/v1/teams/{}/secrets", args.team))?;
            let root = PathBuf::from(&args.output_dir);
            let mut exported = 0;
            for metadata in listing.as_array().into_iter().flatten() {
                let name = metadata["name"].as_str().unwrap_or("");
                if !args.prefix.is_empty() && !name.starts_with(&args.prefix) {
                    continue;
                }
                let response =
                    client.get(&format!("/api/v1/teams/{}/secrets/{}", args.team, name))?;
                let ciphertext = STANDARD
                    .decode(response["ciphertext"].as_str().unwrap_or(""))
                    .map_err(|e| e.to_string())?;
                let plaintext = crypto::decrypt_secret(&team_key, name, &ciphertext)?;
                let path = safe_join(&root, name)?;
                if let Some(parent) = path.parent() {
                    fs::create_dir_all(parent)
                        .map_err(|e| format!("cannot create {}: {e}", parent.display()))?;
                }
                fs::write(&path, &*plaintext)
                    .map_err(|e| format!("cannot write {}: {e}", path.display()))?;
                // Machine-readable for the Bazel repository rule.
                println!("{name}");
                exported += 1;
            }
            eprintln!("Exported {exported} secrets to {}", root.display());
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
    match parse_args(&argv).and_then(|args| run(&args)) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("error: {message}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_all_devices() {
        let args = parse_args(&["apple".to_string(), "profile".to_string(), "--all-devices".to_string()]).unwrap();
        assert!(args.all_devices);
        let args = parse_args(&["apple".to_string(), "profile".to_string()]).unwrap();
        assert!(!args.all_devices);
    }

    #[test]
    fn infers_the_store_from_the_path() {
        assert_eq!(inferred_store("android/keystore.jks"), "android");
        assert_eq!(inferred_store("apple/asc-key.p8"), "apple");
        assert_eq!(inferred_store("microsoft/entra.json"), "microsoft");
        assert_eq!(inferred_store("play-service.json"), "generic");
        assert_eq!(inferred_store("custom/thing"), "generic");
    }
}
