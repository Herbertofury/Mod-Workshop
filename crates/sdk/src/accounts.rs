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
    let mut cmd = tools::app_command(&client()?);
    prepare(&mut cmd);
    let result = cmd
        .env("GH_PROMPT_DISABLED", "1")
        .args(args)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .map_err(|_| "Could not run GitHub CLI")?;
    if !result.status.success() || result.stdout.len() > 64 * 1024 {
        return Err(
            "GitHub unavailable. Check connectivity and run mw account github status.".into(),
        );
    }
    Ok(result.stdout)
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
/// Explicit user-only interactive operations. Never pipe prompts or sign-in
/// codes through a server, an assistant or the Workshop event stream.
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
            cmd.args(["login", "--web"]);
        }
        UserAction::Switch(name) | UserAction::SignOut(name) => {
            if !valid_login(name) || !profiles()?.iter().any(|p| p.login == name) {
                return Err("Select a known GitHub profile".into());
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
        }
    }
    let status = cmd
        .args(["--hostname", "github.com"])
        .status()
        .map_err(msg)?;
    if !status.success() {
        return Err("GitHub account operation cancelled or failed".into());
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
