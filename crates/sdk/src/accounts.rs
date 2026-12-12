//! GitHub is an optional provider. Its official client owns authorization and
//! credential storage. Only projected public profile and pack fields cross the
//! process boundary. There is no caller-selected API path, query or host.
use super::*;
use std::{
    io::IsTerminal,
    process::{Command, Stdio},
};
use tools::{Tool, Workstation};

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct Profile {
    pub active: bool,
    pub login: String,
    pub state: String,
    #[serde(rename = "tokenSource")]
    pub storage: String,
}
impl Profile {
    pub fn ready(&self) -> bool {
        self.active && self.state == "success" && self.storage == "keyring"
    }
}
fn file() -> PathBuf {
    config().join("github-cli.json")
}
pub fn bind(path: &Path) -> Result<()> {
    if !path.is_absolute()
        || !path
            .file_name()
            .is_some_and(|s| s.eq_ignore_ascii_case("gh.exe"))
    {
        return Err("Choose the installed GitHub CLI gh.exe by absolute path".into());
    }
    let mut registry = Workstation::default();
    registry.register("gh", "account", path, None, None)?;
    let tool = registry.tool("gh")?;
    save_json(&file(), tool).map_err(msg)
}
fn client() -> Result<PathBuf> {
    if !file().exists() {
        return Err("Run mw account github bind with the path to GitHub CLI".into());
    }
    let tool: Tool = serde_json::from_slice(&fs::read(file()).map_err(msg)?).map_err(msg)?;
    tool.checked(false)
        .map_err(|_| "GitHub CLI changed. Verify the installation and bind it again.".into())
}
fn prepare(cmd: &mut Command) {
    for k in [
        "GH_TOKEN",
        "GITHUB_TOKEN",
        "GH_ENTERPRISE_TOKEN",
        "GITHUB_ENTERPRISE_TOKEN",
        "GH_DEBUG",
        "GH_HOST",
        "GH_REPO",
    ] {
        cmd.env_remove(k);
    }
    cmd.env("GH_NO_UPDATE_NOTIFIER", "1")
        .env("GH_NO_EXTENSION_UPDATE_NOTIFIER", "1")
        .env("NO_COLOR", "1");
}
pub(super) fn read(args: &[&str]) -> Result<Vec<u8>> {
    projected(args)
}
/// Only internal, fixed operations can use the bound client. Discard provider
/// diagnostics and limit both response size and child process lifetime.
pub(super) fn projected(args: &[&str]) -> Result<Vec<u8>> {
    use std::{
        io::Read,
        sync::mpsc,
        time::{Duration, Instant},
    };
    const FAILURE: &str =
        "GitHub unavailable. Check connectivity and run mw account github status.";
    let mut cmd = tools::app_command(&client()?);
    prepare(&mut cmd);
    let mut child = cmd
        .env("GH_PROMPT_DISABLED", "1")
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .and_then(worker::supervise)
        .map_err(|_| "Could not run GitHub CLI")?;
    let stdout = child.stdout.take().ok_or(FAILURE)?;
    let (tx, rx) = mpsc::sync_channel(1);
    let deadline = Instant::now() + Duration::from_secs(30);
    let reader = std::thread::Builder::new()
        .spawn(move || {
            let mut bytes = Vec::new();
            if stdout.take(64 * 1024 + 1).read_to_end(&mut bytes).is_ok() {
                let _ = tx.send(bytes);
            }
        })
        .map_err(|_| FAILURE)?;
    let bytes = rx
        .recv_timeout(deadline.saturating_duration_since(Instant::now()))
        .map_err(|_| FAILURE)?;
    reader.join().map_err(|_| FAILURE)?;
    if bytes.len() > 64 * 1024 {
        return Err(FAILURE.into());
    }
    loop {
        if let Some(status) = child.try_wait().map_err(|_| FAILURE)? {
            return if status.success() {
                Ok(bytes)
            } else {
                Err(FAILURE.into())
            };
        }
        if Instant::now() >= deadline {
            return Err(FAILURE.into());
        }
        std::thread::sleep(Duration::from_millis(15));
    }
}
fn valid_login(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 100
        && s.bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"-_".contains(&c))
        && !s.starts_with('-')
}
pub fn profiles() -> Result<Vec<Profile>> {
    let data = read(&[
        "auth",
        "status",
        "--hostname",
        "github.com",
        "--json",
        "hosts",
        "--jq",
        r#"[.hosts["github.com"][]? | {active,login,state,tokenSource}]"#,
    ])?;
    let mut profiles: Vec<Profile> = serde_json::from_slice(&data)
        .map_err(|_| "GitHub sign-in required. Use mw account github login in your terminal.")?;
    profiles.retain(|p| valid_login(&p.login));
    for p in &mut profiles {
        if p.storage != "keyring" {
            p.storage = "unsupported".into()
        }
        if p.state != "success" {
            p.state = "reauthenticate".into()
        }
    }
    Ok(profiles)
}
/// A coarse health signal safe to show to a separately authorized agent.
/// The host CLI drops usernames, email and all provider diagnostics.
#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
pub struct Readiness {
    pub provider: &'static str,
    pub ready: bool,
    pub state: &'static str,
    pub next_step: &'static str,
}

fn readiness(state: &'static str, next_step: &'static str) -> Readiness {
    Readiness {
        provider: "github",
        ready: state == "ready",
        state,
        next_step,
    }
}
fn projected_readiness(data: &[u8]) -> Readiness {
    #[derive(Deserialize)]
    struct Status {
        active: bool,
        state: String,
        #[serde(rename = "tokenSource")]
        storage: String,
    }
    let unavailable = || {
        readiness(
            "unavailable",
            "Check the official GitHub CLI and connectivity.",
        )
    };
    let Ok(rows) = serde_json::from_slice::<Vec<Status>>(data) else {
        return unavailable();
    };
    match rows.as_slice() {
        [] => readiness(
            "signed_out",
            "Sign in through the official GitHub CLI in a human terminal.",
        ),
        [s] if s.active && s.state != "success" => {
            readiness("reauthenticate", "Check sign-in in a private terminal.")
        }
        [s] if s.active && s.storage != "keyring" => readiness(
            "keyring_required",
            "Use an operating-system keyring profile.",
        ),
        [s] if s.active => readiness("ready", "No sign-in action needed."),
        _ => unavailable(),
    }
}

pub fn status() -> Readiness {
    if !file().is_file() {
        return readiness(
            "unbound",
            "Bind a trusted installation of the official GitHub CLI.",
        );
    }
    match read(&[
        "auth",
        "status",
        "--active",
        "--hostname",
        "github.com",
        "--json",
        "hosts",
        "--jq",
        r#"[.hosts["github.com"][]? | {active,state,tokenSource}]"#,
    ]) {
        Ok(data) => projected_readiness(&data),
        Err(_) => readiness(
            "unavailable",
            "Check the official GitHub CLI and connectivity.",
        ),
    }
}

fn local_logout(help: &[u8]) -> Result<Option<&'static str>> {
    let help = String::from_utf8_lossy(help);
    if help.contains("--no-revoke") {
        Ok(Some("--no-revoke"))
    } else if help.contains("does not revoke authentication tokens") {
        Ok(None)
    } else {
        Err("The installed GitHub CLI does not establish a local-only logout. Review its official controls directly.".into())
    }
}

/// Explicit user-only interactive operations. Never pipe prompts or sign-in
/// codes through a server, an assistant or the Workshop event stream.
#[derive(Clone, Copy)]
pub enum UserAction<'a> {
    Login,
    Switch(&'a str),
    SignOut(&'a str),
}
pub fn interactive(action: UserAction<'_>) -> Result<()> {
    if !std::io::stdin().is_terminal()
        || !std::io::stdout().is_terminal()
        || !std::io::stderr().is_terminal()
    {
        return Err("Account changes require an interactive terminal".into());
    }
    let mut cmd = Command::new(client()?);
    prepare(&mut cmd);
    cmd.arg("auth");
    match action {
        UserAction::Login => {
            eprintln!(
                "Continue in the official GitHub sign-in. Do not paste codes into chat. Verify OS keyring storage before using this account."
            );
            cmd.args(["login", "--web", "--skip-ssh-key"]);
        }
        UserAction::Switch(name) | UserAction::SignOut(name) => {
            if !valid_login(name) {
                return Err("Select a known GitHub profile".into());
            }
            let list = profiles()?;
            let selected = list
                .iter()
                .find(|p| p.login == name)
                .ok_or("Select a known GitHub profile")?;
            if matches!(action, UserAction::Switch(_)) {
                if selected.state != "success" || selected.storage != "keyring" {
                    return Err("Switch requires an authenticated GitHub keyring profile".into());
                }
                if selected.active {
                    return Ok(());
                }
            }
            cmd.args([
                if matches!(action, UserAction::Switch(_)) {
                    "switch"
                } else {
                    "logout"
                },
                "--user",
                name,
            ]);
            if matches!(action, UserAction::SignOut(_))
                && let Some(flag) = local_logout(&read(&["auth", "logout", "--help"])?)?
            {
                cmd.arg(flag);
            }
        }
    }
    let status = cmd
        .args(["--hostname", "github.com"])
        .status()
        .map_err(msg)?;
    if !status.success() {
        return Err("GitHub account operation cancelled or failed".into());
    }
    let current = profiles().map_err(|_| {
        "GitHub CLI finished but its status could not be confirmed. Check your account in a private terminal."
    })?;
    let verified = match action {
        UserAction::Login => current.iter().any(Profile::ready),
        UserAction::Switch(name) => current.iter().any(|p| p.login == name && p.ready()),
        UserAction::SignOut(name) => current.iter().all(|p| p.login != name),
    };
    if !verified {
        return Err("GitHub CLI finished without the requested profile state. Check OS keyring availability and sign-in in a private terminal.".into());
    }
    Ok(())
}
pub fn check_pack(key: &str) -> Result<Value> {
    let (_, repo, revision) = online::github_packs()
        .into_iter()
        .find(|(k, _, _)| *k == key)
        .ok_or("Select a reviewed pack key")?;
    if !profiles()?.iter().any(Profile::ready) {
        return Err("Sign in via GitHub CLI with OS keyring storage first".into());
    }
    let (owner, name) = repo
        .split_once('/')
        .ok_or("Invalid provider configuration")?;
    let raw = read(&[
        "api",
        "--hostname",
        "github.com",
        "graphql",
        "-f",
        "query=query($owner:String!,$name:String!) {repository(owner:$owner,name:$name){viewerHasStarred defaultBranchRef{target{oid}}}}",
        "-f",
        &format!("owner={owner}"),
        "-f",
        &format!("name={name}"),
        "--jq",
        ".data.repository",
    ])?;
    let v: Value = serde_json::from_slice(&raw).map_err(|_| "Unexpected response from GitHub")?;
    let head = v["defaultBranchRef"]["target"]["oid"]
        .as_str()
        .filter(|s| s.len() == 40 && s.bytes().all(|c| c.is_ascii_hexdigit()))
        .ok_or("No current revision for this pack")?;
    let starred = v["viewerHasStarred"]
        .as_bool()
        .ok_or("GitHub returned no star status")?;
    Ok(
        json!({"pack":key,"repository":repo,"reviewed_revision":revision,"current_revision":head,"review_required":head!=revision,"starred":starred}),
    )
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn readiness_exposes_only_an_actionable_status() {
        let record = json!({"active":true,"state":"success","tokenSource":"keyring",
            "login":"test-user","email":"nobody@example.invalid","diagnostic":"private"});
        let check = |v: Value| projected_readiness(&serde_json::to_vec(&v).unwrap());
        let ready = check(json!([record]));
        assert_eq!(
            json!(ready),
            json!({"provider":"github","ready":true,"state":"ready",
            "next_step":"No sign-in action needed."})
        );
        let mut unsupported = record.clone();
        unsupported["tokenSource"] = json!("file");
        let mut expired = record.clone();
        expired["state"] = json!("error");
        for (rows, state) in [
            (json!([]), "signed_out"),
            (json!([unsupported]), "keyring_required"),
            (json!([expired]), "reauthenticate"),
            (json!([record, record]), "unavailable"),
            (json!([{"active":true}]), "unavailable"),
        ] {
            let status = check(rows);
            assert_eq!(status.state, state);
            assert!(!status.ready);
            let rendered = json!(status).to_string();
            assert!(!rendered.contains("test-user") && !rendered.contains('@'));
        }
        assert_eq!(projected_readiness(b"bad json").state, "unavailable");
    }
    #[test]
    fn logout_requires_documented_local_only_behavior() {
        assert_eq!(
            local_logout(b"Use --no-revoke for local removal").unwrap(),
            Some("--no-revoke")
        );
        assert_eq!(
            local_logout(b"This does not revoke authentication tokens.").unwrap(),
            None
        );
        assert!(local_logout(b"May revoke access").is_err());
    }
    #[test]
    fn only_reviewed_reads() {
        for key in ["", "--help", "https://example.org", "x/y", "maki\nother"] {
            assert!(check_pack(key).is_err())
        }
        assert!(valid_login("A-b99"));
        assert!(!valid_login("--host"));
        assert!(!valid_login("a/b"));
    }
    #[test]
    fn os_store_only() {
        let mut p = Profile {
            active: true,
            login: "case".into(),
            state: "success".into(),
            storage: "keyring".into(),
        };
        assert!(p.ready());
        p.storage = "file".into();
        assert!(!p.ready());
    }
}
