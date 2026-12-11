use base64::Engine;
use ed25519_dalek::{Signer, SigningKey};
use std::path::{Path, PathBuf};
use std::process::Command;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let task = args.get(1).map(String::as_str).unwrap_or("check");
    match task {
        "check" => check(),
        "keygen" => keygen(),
        "sign" => {
            let Some(file) = args.get(2) else {
                eprintln!("usage: cargo xtask sign <file> --version <ver>");
                std::process::exit(2);
            };
            let version = args
                .iter()
                .position(|arg| arg == "--version")
                .and_then(|index| args.get(index + 1))
                .cloned();
            let Some(version) = version else {
                eprintln!("sign requires --version <ver>: artifact signature is version-bound");
                std::process::exit(2);
            };
            sign_file(Path::new(file), &version);
        }
        "release" => release(&args[2..]),
        other => {
            eprintln!("unknown task: {other}; usage: cargo xtask check|keygen|sign|release");
            std::process::exit(2);
        }
    }
}

fn key_path() -> PathBuf {
    if let Ok(path) = std::env::var("FINANCE_UPDATE_KEY") {
        if !path.trim().is_empty() {
            return PathBuf::from(path);
        }
    }
    let home = std::env::var("USERPROFILE")
        .or_else(|_| std::env::var("HOME"))
        .unwrap_or_else(|_| ".".to_string());
    PathBuf::from(home)
        .join(".finance")
        .join("keys")
        .join("update-signing.key")
}

fn read_seed() -> [u8; 32] {
    let from_env = std::env::var("FINANCE_UPDATE_KEY")
        .ok()
        .filter(|value| !value.trim().is_empty());
    let raw = match from_env {
        // CI: секрет содержит base64-ключ, локально — путь к файлу.
        Some(value) if Path::new(&value).is_file() => std::fs::read_to_string(&value)
            .unwrap_or_else(|error| panic!("read signing key {value}: {error}")),
        Some(value) => value,
        None => {
            let path = key_path();
            std::fs::read_to_string(&path)
                .unwrap_or_else(|error| panic!("read signing key {}: {error}", path.display()))
        }
    };
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(raw.trim())
        .unwrap_or_else(|error| panic!("decode signing key: {error}"));
    bytes
        .try_into()
        .unwrap_or_else(|_| panic!("signing key must be 32 bytes (base64)"))
}

fn hex_encode(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn keygen() {
    let path = key_path();
    if path.exists() {
        eprintln!(
            "refusing to overwrite existing key: {} (set FINANCE_UPDATE_KEY for a different path)",
            path.display()
        );
        std::process::exit(1);
    }
    let mut seed = [0u8; 32];
    getrandom::fill(&mut seed).expect("os random");
    let signing = SigningKey::from_bytes(&seed);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).expect("create key dir");
    }
    std::fs::write(
        &path,
        base64::engine::general_purpose::STANDARD.encode(seed),
    )
    .expect("write key");
    println!("private_key={}", path.display());
    println!("pubkey={}", hex_encode(signing.verifying_key().as_bytes()));
}

fn sign_file(file: &Path, version: &str) {
    let signing = SigningKey::from_bytes(&read_seed());
    let data =
        std::fs::read(file).unwrap_or_else(|error| panic!("read {}: {error}", file.display()));
    let mut payload = Vec::with_capacity(version.len() + 1 + data.len());
    payload.extend_from_slice(version.as_bytes());
    payload.push(b'\n');
    payload.extend_from_slice(&data);
    let signature =
        base64::engine::general_purpose::STANDARD.encode(signing.sign(&payload).to_bytes());
    let sig_path = PathBuf::from(format!("{}.sig", file.display()));
    std::fs::write(&sig_path, format!("{signature}\n")).expect("write signature");
    println!("signed {} (version {version})", file.display());
    println!("signature={}", sig_path.display());
    println!("pubkey={}", hex_encode(signing.verifying_key().as_bytes()));
}

fn release(args: &[String]) {
    let mut base_url = std::env::var("FINANCE_RELEASE_BASE_URL")
        .unwrap_or_else(|_| "https://example.invalid/finance".to_string());
    let mut notes = std::env::var("FINANCE_RELEASE_NOTES").unwrap_or_default();
    let mut index = 0;
    while index < args.len() {
        match args[index].as_str() {
            "--base-url" => {
                if let Some(value) = args.get(index + 1) {
                    base_url = value.clone();
                    index += 2;
                } else {
                    fail("--base-url requires a value");
                }
            }
            "--notes" => {
                if let Some(value) = args.get(index + 1) {
                    notes = value.clone();
                    index += 2;
                } else {
                    fail("--notes requires a value");
                }
            }
            other => fail(&format!("unknown release argument: {other}")),
        }
    }
    let version = env!("CARGO_PKG_VERSION");
    if version.split('.').count() != 3
        || !version
            .split('.')
            .all(|part| !part.is_empty() && part.chars().all(|c| c.is_ascii_digit()))
    {
        fail("version must be stable x.y.z (no prerelease/build suffix)");
    }
    let base_url = base_url.trim_end_matches('/').to_string();
    let release_dir = PathBuf::from("dist").join("release").join(version);
    std::fs::create_dir_all(&release_dir).expect("create release dir");

    let mut platforms = serde_json::Map::new();
    let candidates = [
        ("windows-x86_64", "target/release/bundle/nsis", "exe"),
        ("linux-x86_64", "target/release/bundle/appimage", "AppImage"),
        ("linux-x86_64-deb", "target/release/bundle/deb", "deb"),
        (
            "windows-x86_64",
            "gui/src-tauri/target/release/bundle/nsis",
            "exe",
        ),
        (
            "linux-x86_64",
            "gui/src-tauri/target/release/bundle/appimage",
            "AppImage",
        ),
        (
            "linux-x86_64-deb",
            "gui/src-tauri/target/release/bundle/deb",
            "deb",
        ),
        ("android", "android/app/build/outputs/apk/release", "apk"),
    ];
    for (platform, directory, extension) in candidates {
        let Some(source) = newest_artifact(Path::new(directory), extension) else {
            eprintln!("skip {platform}: no .{extension} in {directory}");
            continue;
        };
        // deb — вспомогательный артефакт: копируем/подписываем, но в platforms
        // не публикуем (updater платформы linux-x86_64 использует AppImage).
        let publish = platform != "linux-x86_64-deb";
        let file_name = source
            .file_name()
            .map(|name| name.to_string_lossy().to_string())
            .unwrap_or_else(|| format!("finance-{version}.{extension}"));
        if extension != "apk" && !file_name.contains(version) {
            eprintln!("skip {platform}: {file_name} is not version {version}");
            continue;
        }
        let target = release_dir.join(&file_name);
        std::fs::copy(&source, &target).expect("copy artifact");
        let bytes = std::fs::read(&target).expect("read artifact");
        let signature = sign_bytes(version, &bytes);
        let sig_path = PathBuf::from(format!("{}.sig", target.display()));
        std::fs::write(&sig_path, format!("{signature}\n")).expect("write signature");
        let sha = sha256_hex(&bytes);
        std::fs::write(
            PathBuf::from(format!("{}.sha256", target.display())),
            format!("{sha}  {file_name}\n"),
        )
        .expect("write checksum");
        if publish {
            platforms.insert(
                platform.to_string(),
                serde_json::json!({
                    "url": format!("{base_url}/{file_name}"),
                    "signature": signature,
                    "sha256": sha,
                }),
            );
        }
        println!(
            "artifact {platform}: {} ({} bytes)",
            target.display(),
            bytes.len()
        );
    }
    if platforms.is_empty() {
        fail("no artifacts found; build installers first");
    }
    let mut mirrors = vec![format!("{base_url}/manifest.json")];
    if let Ok(repo) = std::env::var("FINANCE_GITHUB_REPO") {
        if !repo.trim().is_empty() {
            mirrors.push(format!(
                "https://github.com/{}/releases/download/v{version}/manifest.json",
                repo.trim()
            ));
        }
    }
    let manifest = serde_json::json!({
        "version": version,
        "pub_date": chrono::Utc::now().to_rfc3339(),
        "notes": notes,
        "platforms": platforms,
        "mirrors": mirrors,
    });
    let path = release_dir.join("manifest.json");
    std::fs::write(
        &path,
        serde_json::to_string_pretty(&manifest).expect("serialize manifest"),
    )
    .expect("write manifest");
    println!("manifest: {}", path.display());
    println!("base_url={base_url}");
    println!("version={version}");
}

fn newest_artifact(directory: &Path, extension: &str) -> Option<PathBuf> {
    let entries = std::fs::read_dir(directory).ok()?;
    let mut best: Option<(std::time::SystemTime, PathBuf)> = None;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().is_some_and(|ext| ext == extension) {
            let modified = entry
                .metadata()
                .ok()
                .and_then(|metadata| metadata.modified().ok())
                .unwrap_or(std::time::UNIX_EPOCH);
            if best.as_ref().is_none_or(|(time, _)| modified > *time) {
                best = Some((modified, path));
            }
        }
    }
    best.map(|(_, path)| path)
}

fn sha256_hex(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

fn sign_bytes(version: &str, bytes: &[u8]) -> String {
    let signing = SigningKey::from_bytes(&read_seed());
    let mut payload = Vec::with_capacity(version.len() + 1 + bytes.len());
    payload.extend_from_slice(version.as_bytes());
    payload.push(b'\n');
    payload.extend_from_slice(bytes);
    base64::engine::general_purpose::STANDARD.encode(signing.sign(&payload).to_bytes())
}

fn fail(message: &str) -> ! {
    eprintln!("release: {message}");
    std::process::exit(1);
}

fn check() {
    run("cargo", &["fmt", "--all", "--", "--check"]);
    run(
        "cargo",
        &[
            "clippy",
            "--workspace",
            "--all-targets",
            "--",
            "-D",
            "warnings",
        ],
    );
    run("cargo", &["test", "--workspace"]);
    let npm = if cfg!(windows) { "npm.cmd" } else { "npm" };
    run_in(npm, &["run", "build"], "gui");
    println!("xtask check: all steps passed");
}

fn run(program: &str, args: &[&str]) {
    run_in(program, args, ".");
}

fn run_in(program: &str, args: &[&str], dir: &str) {
    println!("> {program} {} (in {dir})", args.join(" "));
    let status = Command::new(program)
        .args(args)
        .current_dir(dir)
        .status()
        .unwrap_or_else(|e| panic!("failed to spawn {program}: {e}"));
    if !status.success() {
        eprintln!("step failed: {program} {}", args.join(" "));
        std::process::exit(status.code().unwrap_or(1));
    }
}
