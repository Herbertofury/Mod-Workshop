//! One user-reviewed change to a public GitHub repository star or creator follow.
//! The pinned official CLI owns authentication. This module is not an RPC service.
use crate::{
    Result, accounts,
    library::follows::{Delta, Entry, Kind, Store},
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{
    path::Path,
    time::{SystemTime, UNIX_EPOCH},
};

const TTL: u64 = 300;
mod attempts;
#[cfg(test)]
mod tests;
const INVALID: &str = "Choose a public GitHub creator login or an exact owner/repository name";
const PROFILE: &str = "Select the active GitHub CLI profile with OS keyring storage";
const STALE: &str = "This review is no longer current. Preview the exact action again.";
const UNAVAILABLE: &str = "GitHub could not confirm this public item and its current state";
const UNVERIFIED: &str = "The outcome is uncertain. Check GitHub and refresh before any further action. No automatic retry.";
const LOCAL: &str = "Check this library's saved GitHub entries before changing the remote state";

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Action {
    Star,
    Unstar,
    Follow,
    Unfollow,
}
impl std::str::FromStr for Action {
    type Err = String;
    fn from_str(s: &str) -> Result<Self> {
        match s {
            "star" => Ok(Self::Star),
            "unstar" => Ok(Self::Unstar),
            "follow" => Ok(Self::Follow),
            "unfollow" => Ok(Self::Unfollow),
            _ => Err("Choose star, unstar, follow, or unfollow".into()),
        }
    }
}
impl std::fmt::Display for Action {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Star => "star",
            Self::Unstar => "unstar",
            Self::Follow => "follow",
            Self::Unfollow => "unfollow",
        })
    }
}
impl Action {
    pub fn desired(self) -> bool {
        matches!(self, Self::Star | Self::Follow)
    }
    pub fn kind(self) -> Kind {
        if matches!(self, Self::Star | Self::Unstar) {
            Kind::Favorite
        } else {
            Kind::Creator
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Plan {
    pub schema: u8,
    pub login: String,
    pub action: Action,
    pub target: String,
    pub url: String,
    pub current: bool,
    pub desired: bool,
    pub issued_at: u64,
    pub expires_at: u64,
    pub fingerprint: String,
    identity_sha256: String,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct Receipt {
    pub plan: Plan,
    /// An approved operation was handed to the provider transport.
    pub submitted: bool,
    /// The provider echoed the expected target, request ID and desired state.
    pub acknowledged: bool,
    /// A fresh query saw the requested change after submission.
    pub changed: bool,
    /// A fresh query verified the active account, target and requested state.
    pub verified: bool,
    /// The account-specific local projection accepted the observation.
    pub local_updated: bool,
    pub note: String,
}

fn now() -> Result<u64> {
    Ok(SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|_| "Check the system clock")?
        .as_secs())
}
fn hash(v: &impl Serialize) -> Result<String> {
    Ok(format!(
        "{:x}",
        Sha256::digest(serde_json::to_vec(v).map_err(crate::msg)?)
    ))
}
fn login_ok(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 39
        && !s.starts_with('-')
        && !s.ends_with('-')
        && !s.contains("--")
        && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
}
fn check(login: &str, action: Action, target: &str) -> Result<()> {
    if !login_ok(login) {
        return Err(PROFILE.into());
    }
    let ok = match action.kind() {
        Kind::Favorite => target.split_once('/').is_some_and(|(owner, name)| {
            login_ok(owner)
                && !name.is_empty()
                && name.len() <= 100
                && !name.starts_with('-')
                && !matches!(name, "." | "..")
                && !name.to_ascii_lowercase().ends_with(".git")
                && name
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
        }),
        Kind::Creator => login_ok(target) && !login.eq_ignore_ascii_case(target),
        _ => false,
    };
    if !ok {
        return Err(INVALID.into());
    }
    // Reject credential-like names using the same rules as the account partition.
    link(action.kind(), target)
        .canonical("github")
        .map_err(|_| INVALID)?;
    Ok(())
}
fn link(kind: Kind, target: &str) -> Entry {
    Entry {
        kind,
        id: target.into(),
        title: target.into(),
        url: format!("https://github.com/{target}"),
        collections: vec![],
    }
}
#[derive(Clone)]
struct Observation {
    login: String,
    viewer_id: String,
    target: String,
    target_id: String,
    current: bool,
}
impl Observation {
    fn identity(&self) -> Result<String> {
        hash(&("github.com", &self.viewer_id, &self.target_id))
    }
    fn matches(&self, plan: &Plan) -> bool {
        self.login == plan.login
            && self.target == plan.target
            && self.identity().is_ok_and(|v| v == plan.identity_sha256)
    }
}
impl Plan {
    /// Validate the review before showing the final human confirmation prompt.
    pub fn check_approval(&self, approval: &str) -> Result<()> {
        self.validate(approval, now()?)
    }
    fn sign(&self) -> Result<String> {
        hash(&(
            "mw/github-review",
            self.schema,
            &self.login,
            self.action,
            &self.target,
            &self.url,
            self.current,
            self.desired,
            self.issued_at,
            self.expires_at,
            &self.identity_sha256,
        ))
    }
    fn validate(&self, approval: &str, time: u64) -> Result<()> {
        check(&self.login, self.action, &self.target)?;
        if self.schema != 1
            || self.desired != self.action.desired()
            || self.url != format!("https://github.com/{}", self.target)
            || self.issued_at.checked_add(TTL) != Some(self.expires_at)
            || self.issued_at > time
            || time >= self.expires_at
            || self.identity_sha256.len() != 64
            || approval != self.fingerprint
            || self.sign()? != self.fingerprint
        {
            return Err(STALE.into());
        }
        Ok(())
    }
}

trait Provider {
    fn read(&self, login: &str, action: Action, target: &str) -> Result<Observation>;
    fn confirm_profile(&self, login: &str) -> Result<()>;
    fn submit(&self, plan: &Plan, target_id: &str) -> Result<()>;
}

struct Github;

const REPOSITORY: &str = "query=query($owner:String!,$repo:String!){viewer{id login} target:repository(owner:$owner,name:$repo,followRenames:false){id name:nameWithOwner visibility current:viewerHasStarred}}";
const CREATOR: &str = "query=query($creator:String!){viewer{id login} target:user(login:$creator){id name:login current:viewerIsFollowing viewerCanFollow isViewer}}";
fn operation(action: Action) -> &'static str {
    match action {
        Action::Star => {
            "query=mutation($id:ID!,$request:String!){change:addStar(input:{starrableId:$id,clientMutationId:$request}){clientMutationId target:starrable{id current:viewerHasStarred}}}"
        }
        Action::Unstar => {
            "query=mutation($id:ID!,$request:String!){change:removeStar(input:{starrableId:$id,clientMutationId:$request}){clientMutationId target:starrable{id current:viewerHasStarred}}}"
        }
        Action::Follow => {
            "query=mutation($id:ID!,$request:String!){change:followUser(input:{userId:$id,clientMutationId:$request}){clientMutationId target:user{id current:viewerIsFollowing}}}"
        }
        Action::Unfollow => {
            "query=mutation($id:ID!,$request:String!){change:unfollowUser(input:{userId:$id,clientMutationId:$request}){clientMutationId target:user{id current:viewerIsFollowing}}}"
        }
    }
}

fn data(bytes: &[u8]) -> Result<Value> {
    let obj: Value = serde_json::from_slice(bytes).map_err(|_| UNAVAILABLE)?;
    if obj.get("errors").is_some() || !obj["data"].is_object() {
        return Err(UNAVAILABLE.into());
    }
    Ok(obj)
}
fn node_id(node: &Value) -> Result<String> {
    node["id"]
        .as_str()
        .filter(|s| {
            !s.is_empty()
                && s.len() <= 256
                && s.bytes()
                    .all(|c| c.is_ascii_alphanumeric() || b"+/=-_".contains(&c))
        })
        .map(str::to_owned)
        .ok_or_else(|| UNAVAILABLE.into())
}

fn observed(login: &str, action: Action, target: &str, bytes: &[u8]) -> Result<Observation> {
    let response = data(bytes)?;
    let viewer = &response["data"]["viewer"];
    let item = &response["data"]["target"];
    let actual_login = viewer["login"].as_str().ok_or(PROFILE)?;
    let actual_target = item["name"].as_str().ok_or(UNAVAILABLE)?;
    if !actual_login.eq_ignore_ascii_case(login) {
        return Err(PROFILE.into());
    }
    if !actual_target.eq_ignore_ascii_case(target) {
        return Err(UNAVAILABLE.into());
    }
    check(actual_login, action, actual_target)?;
    let current = item["current"].as_bool().ok_or(UNAVAILABLE)?;
    let viewer_id = node_id(viewer)?;
    let target_id = node_id(item)?;
    if target_id == viewer_id
        || (action.kind() == Kind::Favorite && item["visibility"] != "PUBLIC")
        || (action.kind() == Kind::Creator
            && (item["isViewer"] != false
                || (action == Action::Follow && !current && item["viewerCanFollow"] != true)))
    {
        return Err(UNAVAILABLE.into());
    }
    Ok(Observation {
        login: actual_login.into(),
        target: actual_target.into(),
        viewer_id,
        target_id,
        current,
    })
}

fn acknowledgement(plan: &Plan, target_id: &str, bytes: &[u8]) -> Result<()> {
    let response = data(bytes)?;
    let change = &response["data"]["change"];
    if change["clientMutationId"] != plan.fingerprint
        || change["target"]["id"] != target_id
        || change["target"]["current"] != plan.desired
    {
        return Err(UNVERIFIED.into());
    }
    Ok(())
}

impl Provider for Github {
    fn confirm_profile(&self, login: &str) -> Result<()> {
        let mut profiles = accounts::profiles()?.into_iter().filter(|p| p.active);
        let p = profiles.next().ok_or(PROFILE)?;
        if !p.ready() || !p.login.eq_ignore_ascii_case(login) || profiles.next().is_some() {
            return Err(PROFILE.into());
        }
        Ok(())
    }
    fn read(&self, login: &str, action: Action, target: &str) -> Result<Observation> {
        check(login, action, target)?;
        self.confirm_profile(login)?;
        let bytes = if let Some((owner, repo)) = target.split_once('/') {
            accounts::read(&[
                "api",
                "--hostname",
                "github.com",
                "graphql",
                "-f",
                REPOSITORY,
                "-f",
                &format!("owner={owner}"),
                "-f",
                &format!("repo={repo}"),
            ])?
        } else {
            accounts::read(&[
                "api",
                "--hostname",
                "github.com",
                "graphql",
                "-f",
                CREATOR,
                "-f",
                &format!("creator={target}"),
            ])?
        };
        observed(login, action, target, &bytes)
    }
    fn submit(&self, plan: &Plan, target_id: &str) -> Result<()> {
        let bytes = accounts::projected(&[
            "api",
            "--hostname",
            "github.com",
            "graphql",
            "-f",
            operation(plan.action),
            "-f",
            &format!("id={target_id}"),
            "-f",
            &format!("request={}", plan.fingerprint),
        ])?;
        acknowledgement(plan, target_id, &bytes)
    }
}

fn prepare(
    provider: &impl Provider,
    login: &str,
    action: Action,
    target: &str,
    clock: impl Fn() -> Result<u64>,
) -> Result<Plan> {
    check(login, action, target)?;
    let row = provider.read(login, action, target)?;
    let issued_at = clock()?;
    let mut plan = Plan {
        schema: 1,
        identity_sha256: row.identity()?,
        login: row.login,
        url: format!("https://github.com/{}", row.target),
        target: row.target,
        action,
        current: row.current,
        desired: action.desired(),
        issued_at,
        expires_at: issued_at.checked_add(TTL).ok_or(STALE)?,
        fingerprint: String::new(),
    };
    plan.fingerprint = plan.sign()?;
    Ok(plan)
}

/// Read-only. Use a worker thread and show the exact active login, public page,
/// proposed state, expiry and fingerprint to the user before asking for approval.
pub fn preview(login: &str, action: Action, target: &str) -> Result<Plan> {
    prepare(&Github, login, action, target, now)
}

/// Call only after a fresh human approval of this specific plan. Never retry
/// automatically on an ambiguous transport result. No account grants via MCP.
pub fn apply(root: &Path, plan: &Plan, approval: &str) -> Result<Receipt> {
    commit(&Github, root, plan, approval, now)
}

fn commit(
    provider: &impl Provider,
    root: &Path,
    plan: &Plan,
    approval: &str,
    clock: impl Fn() -> Result<u64>,
) -> Result<Receipt> {
    plan.validate(approval, clock()?)?;
    let current = provider.read(&plan.login, plan.action, &plan.target)?;
    if !current.matches(plan)
        || (current.current != plan.desired && current.current != plan.current)
    {
        return Err(STALE.into());
    }
    let store = Store::open(root, "github", &plan.login.to_ascii_lowercase()).map_err(|_| LOCAL)?;
    store.list().map_err(|_| LOCAL)?;
    let mut receipt = Receipt {
        plan: plan.clone(),
        submitted: false,
        acknowledged: false,
        changed: false,
        verified: true,
        local_updated: false,
        note: String::new(),
    };
    if current.current != plan.desired {
        provider.confirm_profile(&plan.login)?;
        let dispatch_time = clock()?;
        plan.validate(approval, dispatch_time)?;
        attempts::reserve(root, plan, dispatch_time)?;
        plan.validate(approval, clock()?)?;
        receipt.submitted = true;
        receipt.acknowledged = provider.submit(plan, &current.target_id).is_ok();
        receipt.verified = provider
            .read(&plan.login, plan.action, &plan.target)
            .is_ok_and(|after| after.matches(plan) && after.current == plan.desired);
        if !receipt.verified {
            receipt.note = UNVERIFIED.into();
            return Ok(receipt);
        }
        receipt.changed = true;
    }
    let kind = plan.action.kind();
    let delta = if plan.desired {
        Delta::Save(link(kind, &plan.target))
    } else {
        Delta::Remove {
            kind,
            id: plan.target.clone(),
        }
    };
    let update = store.delta(vec![delta]);
    receipt.local_updated = update.is_ok();
    let remote = match (receipt.submitted, receipt.acknowledged) {
        (false, _) => "GitHub already matched. No change request was sent.",
        (true, true) => "GitHub confirmed the update.",
        (true, false) => {
            "GitHub now matches the requested state. The original submission was not acknowledged."
        }
    };
    let local = match update {
        Ok(r) if r.conflicts > 0 => "Review retained local differences separately.",
        Ok(_) => "The local observation is current.",
        Err(_) => {
            "Local refresh failed. Review this profile and pull again without repeating the remote change."
        }
    };
    receipt.note = format!("{remote} {local}");
    Ok(receipt)
}
