//! Client for the secret store: identity and envelope operations.

mod crypto;

use std::env;
use std::fs;
use std::path::Path;
use std::process::ExitCode;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;

const USAGE: &str = "\
usage:
  secretctl keygen --output <identity.key> [--password-env <name> | --password-path <file>]
  secretctl pubkey --key <identity.key> [--output <public.key>] [--password-env <name> | --password-path <file>]
  secretctl wrap --recipient <public.key> --input <file> --output <envelope>
  secretctl unwrap --key <identity.key> --input <envelope> --output <file> [--password-env <name> | --password-path <file>]";

#[derive(Default)]
struct Args {
    command: String,
    output: String,
    password_env: String,
    password_path: String,
    key: String,
    recipient: String,
    input: String,
}

fn parse_args(argv: &[String]) -> Result<Args, String> {
    let mut args = Args {
        password_env: "SECRETCTL_PASSWORD".to_string(),
        ..Default::default()
    };
    let mut index = 0;
    if let Some(command) = argv.first() {
        args.command = command.clone();
        index = 1;
    }
    while index < argv.len() {
        let flag = argv[index].as_str();
        let value = argv
            .get(index + 1)
            .ok_or_else(|| format!("{flag} needs a value"))?;
        match flag {
            "--output" => args.output = value.clone(),
            "--password-env" => args.password_env = value.clone(),
            "--password-path" => args.password_path = value.clone(),
            "--key" => args.key = value.clone(),
            "--recipient" => args.recipient = value.clone(),
            "--input" => args.input = value.clone(),
            other => return Err(format!("unknown argument: {other}")),
        }
        index += 2;
    }
    if args.command.is_empty() {
        return Err("a subcommand is required".to_string());
    }
    Ok(args)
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
        Err(_) => Err(format!("environment variable {} is not set", args.password_env)),
    }
}

fn run(args: &Args) -> Result<(), String> {
    match args.command.as_str() {
        "keygen" => {
            let identity = crypto::Identity::generate();
            identity.save(Path::new(&args.output), &password(args)?)?;
            println!("Wrote identity to {}", args.output);
            println!("Fingerprint: {}", identity.public_key().fingerprint());
            Ok(())
        }
        "pubkey" => {
            let identity = crypto::Identity::load(Path::new(&args.key), &password(args)?)?;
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
            let recipient = crypto::PublicKey::from_bytes(&fs::read(&args.recipient).map_err(
                |e| format!("cannot read {}: {e}", args.recipient),
            )?)?;
            let key = fs::read(&args.input).map_err(|e| format!("cannot read {}: {e}", args.input))?;
            let envelope = crypto::wrap(&recipient, &key)?;
            fs::write(&args.output, envelope)
                .map_err(|e| format!("cannot write {}: {e}", args.output))
        }
        "unwrap" => {
            let identity = crypto::Identity::load(Path::new(&args.key), &password(args)?)?;
            let envelope = fs::read(&args.input)
                .map_err(|e| format!("cannot read {}: {e}", args.input))?;
            let key = crypto::unwrap(&identity, &envelope)?;
            fs::write(&args.output, key).map_err(|e| format!("cannot write {}: {e}", args.output))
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
