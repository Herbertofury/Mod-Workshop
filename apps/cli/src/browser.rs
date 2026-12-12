//! First consumer of Noxviola's canonical native host contract.
//! The desktop studio will use the same owner; this CLI is not a docked view.
use clap::Subcommand;
#[cfg(feature = "noxviola-browser")]
use std::path::PathBuf;

const SOURCE_REVISION: &str = "1839a90d42a20731469970e4b3de0bb4792db7b9";

#[derive(Subcommand)]
pub enum BrowserAction {
    /// Inspect the pinned Noxviola integration without opening the vault.
    Status {
        /// Print a compact, single-line JSON result.
        #[arg(long)]
        json: bool,
    },
    /// Validate one private v1 HostLaunch on stdin. No file, profile, network or renderer access.
    Check {
        /// Print a compact, single-line JSON result.
        #[arg(long)]
        json: bool,
    },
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
        BrowserAction::Status { json } => output(
            json,
            serde_json::json!({
                "owner": "Herbertofury/Noxviola",
                "source_revision": SOURCE_REVISION,
                "integration": "process-host-v1-candidate",
                "compiled_with_host": cfg!(feature = "noxviola-browser"),
                "docked_rendering_verified": false,
                "native_runtime_verified": false,
                "stable_release": false,
                "needs": "build and verify the matching Noxviola native executable; explicit opt-in"
            }),
        ),
        BrowserAction::Check { json } => check(json),
        #[cfg(feature = "noxviola-browser")]
        BrowserAction::Open {
            executable,
            expected_sha256,
            data_root,
            profile,
            url,
        } => {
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
                return Err(std::io::Error::other(format!(
                    "Noxviola process exited with {status}"
                ))
                .into());
            }
            // Exit status is not proof of successful page navigation, rendering or docking.
            println!(
                "{}",
                serde_json::json!({"process_exited": true, "exit_success": true, "rendering_verified": false})
            );
            Ok(())
        }
    }
}

fn output(compact: bool, value: serde_json::Value) -> Result<(), Box<dyn std::error::Error>> {
    if compact {
        println!("{value}");
    } else {
        println!("{}", serde_json::to_string_pretty(&value)?);
    }
    Ok(())
}

#[cfg(not(feature = "noxviola-browser"))]
fn check(_: bool) -> Result<(), Box<dyn std::error::Error>> {
    Err("Noxviola host not compiled; enable the noxviola-browser feature".into())
}

#[cfg(feature = "noxviola-browser")]
fn check(compact: bool) -> Result<(), Box<dyn std::error::Error>> {
    use noxviola_core::host::{HostLaunch, PROTOCOL};
    // Read and round-trip through the upstream bounded codec. Never create a
    // profile or call run_verified here. Do not echo input, paths or parse errors.
    let launch = HostLaunch::read_from(std::io::stdin().lock())
        .map_err(|_| "invalid Noxviola host request; check the v1 schema and input size")?;
    if launch.consumer != "mod-workshop" {
        return Err("host request is not for Mod Workshop".into());
    }
    let mut encoded = Vec::new();
    launch
        .write_to(&mut encoded)
        .map_err(|_| "host request cannot be encoded")?;
    let decoded =
        HostLaunch::read_from(encoded.as_slice()).map_err(|_| "host request cannot be decoded")?;
    if decoded != launch {
        return Err("Noxviola host round trip changed the request".into());
    }
    output(
        compact,
        serde_json::json!({
            "schema": "mw.browser.check.v1",
            "source_revision": SOURCE_REVISION,
            "protocol": PROTOCOL,
            "request_verified": true,
            "launched": false,
            "rendering_verified": false,
            "profile_checked": false
        }),
    )
}

#[cfg(feature = "noxviola-browser")]
fn verify_executable(path: &std::path::Path, expected: &str) -> std::io::Result<()> {
    use sha2::{Digest, Sha256};
    use std::io::{self, Read};
    if expected.len() != 64 || !expected.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "expected SHA-256 must be 64 hex digits",
        ));
    }
    if !std::fs::metadata(path)?.is_file() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "browser executable must be a regular file",
        ));
    }
    let mut file = std::fs::File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buffer = [0u8; 64 * 1024];
    loop {
        let n = file.read(&mut buffer)?;
        if n == 0 {
            break;
        }
        hasher.update(&buffer[..n]);
    }
    if !format!("{:x}", hasher.finalize()).eq_ignore_ascii_case(expected) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "browser executable SHA-256 mismatch",
        ));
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
