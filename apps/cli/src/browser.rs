//! First consumer of Noxviola's canonical native host contract.
//! The desktop studio will use the same owner; this CLI is not a docked view.
use clap::Subcommand;
#[cfg(feature = "noxviola-browser")]
use std::path::PathBuf;

const SOURCE_REVISION: &str = "2122e9f14f844fbbb8b4d2dd00a24e7b59382787";

#[derive(Subcommand)]
pub enum BrowserAction {
    /// Inspect the pinned Noxviola integration without opening the vault.
    Status,
    /// Open a separate native Noxviola process using a verified local candidate.
    #[cfg(feature = "noxviola-browser")]
    Open {
        #[arg(long)]
        executable: PathBuf,
        #[arg(long)]
        expected_sha256: String,
        #[arg(long)]
        data_root: PathBuf,
        #[arg(long)]
        profile: String,
        /// Credential-free HTTP(S) URL. Do not put tokens in command-line URLs.
        url: String,
    },
}

pub fn run(action: BrowserAction) -> Result<(), Box<dyn std::error::Error>> {
    match action {
        BrowserAction::Status => {
            println!("{}", serde_json::to_string_pretty(&serde_json::json!({
                "owner": "Herbertofury/Noxviola",
                "source_revision": SOURCE_REVISION,
                "integration": "process-host-v1-candidate",
                "compiled_with_host": cfg!(feature = "noxviola-browser"),
                "docked_rendering_verified": false,
                "native_runtime_verified": false,
                "stable_release": false,
                "needs": "build and verify the matching Noxviola native executable; explicit opt-in"
            }))?);
            Ok(())
        }
        #[cfg(feature = "noxviola-browser")]
        BrowserAction::Open { executable, expected_sha256, data_root, profile, url } => {
            use noxviola_core::host::{HostLaunch, PROTOCOL};
            let launch = HostLaunch {
                version: PROTOCOL,
                consumer: "mod-workshop".into(),
                profile,
                data_root,
                url,
            };
            launch.validate()?;
            let executable = std::fs::canonicalize(executable)?;
            verify_executable(&executable, &expected_sha256)?;
            let status = launch.run_verified(&executable)?;
            if !status.success() {
                return Err(std::io::Error::other(format!("Noxviola process exited with {status}")).into());
            }
            // Exit status is not proof of successful page navigation, rendering or docking.
            println!("{}", serde_json::json!({"process_exited": true, "exit_success": true, "rendering_verified": false}));
            Ok(())
        }
    }
}

#[cfg(feature = "noxviola-browser")]
fn verify_executable(path: &std::path::Path, expected: &str) -> std::io::Result<()> {
    use sha2::{Digest, Sha256};
    use std::io::{self, Read};
    if expected.len() != 64 || !expected.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "expected SHA-256 must be 64 hex digits"));
    }
    if !std::fs::metadata(path)?.is_file() {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "browser executable must be a regular file"));
    }
    let mut file = std::fs::File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buffer = [0u8; 64 * 1024];
    loop {
        let n = file.read(&mut buffer)?;
        if n == 0 { break; }
        hasher.update(&buffer[..n]);
    }
    if !format!("{:x}", hasher.finalize()).eq_ignore_ascii_case(expected) {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "browser executable SHA-256 mismatch"));
    }
    Ok(())
}

#[cfg(all(test, feature = "noxviola-browser"))]
mod tests {
    use super::*;
    #[test]
    fn rejects_wrong_digest_before_process_launch() {
        assert!(verify_executable(std::path::Path::new("not-a-browser"), "bad").is_err());
        let exe = std::env::current_exe().unwrap();
        assert!(verify_executable(&exe, &"0".repeat(64)).is_err());
    }
}
