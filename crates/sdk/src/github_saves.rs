//! Project only public stars and follows through the installed GitHub CLI.
//! Pulls never modify GitHub. No RPC method exposes account subscriptions.
use super::{
    Result, accounts,
    library::follows::{Entry, Kind, Report, Store},
    msg,
};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeSet, path::Path};

#[derive(Serialize, Debug)]
pub struct Summary {
    pub stars: usize,
    pub creators: usize,
    pub report: Report,
}
#[derive(Deserialize)]
struct Page {
    login: String,
    count: usize,
    next: bool,
    cursor: Option<String>,
    names: Vec<String>,
    received: usize,
}
fn valid(kind: Kind, name: &str) -> bool {
    let word = |s: &str| {
        !s.is_empty()
            && s.len() <= 120
            && s != "."
            && s != ".."
            && !s.starts_with('-')
            && s.bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
    };
    match kind {
        Kind::Creator => word(name) && !name.contains('.'),
        Kind::Favorite => name
            .split_once('/')
            .is_some_and(|(owner, repo)| word(owner) && word(repo)),
        _ => false,
    }
}
pub fn active() -> Result<String> {
    accounts::profiles()?
        .into_iter()
        .find(accounts::Profile::ready)
        .map(|p| p.login)
        .ok_or_else(|| "Sign in using GitHub CLI with OS keyring storage".into())
}
fn fetch(kind: Kind, cursor: Option<&str>) -> Result<Page> {
    let (query, project) = match kind {
        Kind::Favorite => (
            "query=query($cursor:String){viewer{login starredRepositories(first:100,after:$cursor){totalCount pageInfo{hasNextPage endCursor} nodes{isPrivate nameWithOwner}}}}",
            ".data.viewer | .login as $name | .starredRepositories | {login:$name,count:.totalCount,next:.pageInfo.hasNextPage,cursor:.pageInfo.endCursor,received:(.nodes|length),names:[.nodes[]|select(.isPrivate==false)|.nameWithOwner]}",
        ),
        Kind::Creator => (
            "query=query($cursor:String){viewer{login following(first:100,after:$cursor){totalCount pageInfo{hasNextPage endCursor} nodes{login}}}}",
            ".data.viewer | .login as $name | .following | {login:$name,count:.totalCount,next:.pageInfo.hasNextPage,cursor:.pageInfo.endCursor,received:(.nodes|length),names:[.nodes[].login]}",
        ),
        _ => return Err("GitHub collections require separate provider support".into()),
    };
    let mut args = vec![
        "api",
        "--hostname",
        "github.com",
        "graphql",
        "-f",
        query,
        "--jq",
        project,
    ];
    let arg;
    if let Some(after) = cursor {
        if after.is_empty() || after.len() > 1024 || after.chars().any(char::is_control) {
            return Err("Invalid page cursor".into());
        }
        arg = format!("cursor={after}");
        args.extend(["-f", &arg]);
    }
    serde_json::from_slice(&accounts::read(&args)?)
        .map_err(|_| "Incomplete GitHub response. Local saves are unchanged".into())
}

fn collect(
    login: &str,
    kind: Kind,
    mut page: impl FnMut(Option<&str>) -> Result<Page>,
) -> Result<Vec<Entry>> {
    let mut cursor: Option<String> = None;
    let mut seen = BTreeSet::new();
    let mut total = None;
    let mut received = 0;
    let mut rows = Vec::new();
    for _ in 0..250 {
        let p = page(cursor.as_deref())?;
        if !p.login.eq_ignore_ascii_case(login)
            || total.is_some_and(|n| n != p.count)
            || p.received > 100
            || p.received < p.names.len()
            || p.count > 25000
        {
            return Err("GitHub account or result set changed. Local saves are unchanged".into());
        }
        total = Some(p.count);
        received += p.received;
        for name in p.names {
            if !valid(kind, &name) || !seen.insert(name.to_ascii_lowercase()) {
                return Err("Incomplete or inconsistent public list. Please retry".into());
            }
            rows.push(Entry {
                kind,
                id: name.clone(),
                title: name.clone(),
                url: format!("https://github.com/{name}"),
                collections: Vec::new(),
            });
        }
        if !p.next {
            if p.count != received {
                return Err("GitHub list ended early. Please retry".into());
            }
            return Ok(rows);
        }
        if p.received == 0 || p.cursor.is_none() || p.cursor == cursor {
            return Err("GitHub did not return a usable next page".into());
        }
        cursor = p.cursor;
    }
    Err("The requested list exceeds the synchronization limit".into())
}
pub fn store(root: &Path) -> Result<Store> {
    Store::open(root, "github", &active()?.to_ascii_lowercase()).map_err(msg)
}
/// Refresh a complete, account-specific public listing. The partition is determined from
/// the client, never from account information embedded in an imported asset.
pub fn pull(root: &Path) -> Result<Summary> {
    let login = active()?;
    let mut list = collect(&login, Kind::Favorite, |c| fetch(Kind::Favorite, c))?;
    let stars = list.len();
    let people = collect(&login, Kind::Creator, |c| fetch(Kind::Creator, c))?;
    let creators = people.len();
    list.extend(people);
    if active()? != login {
        return Err("Account changed during sync".into());
    }
    let store = Store::open(root, "github", &login.to_ascii_lowercase()).map_err(msg)?;
    let report = store.snapshot(list).map_err(msg)?;
    Ok(Summary {
        stars,
        creators,
        report,
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    fn page(n: usize) -> Page {
        Page {
            login: "sample".into(),
            count: n,
            next: false,
            cursor: None,
            received: 1,
            names: vec!["Demo/Pack".into()],
        }
    }
    #[test]
    fn incomplete_or_switched_account_fails_before_writing() {
        assert!(collect("sample", Kind::Favorite, |_| Ok(page(2))).is_err());
        assert!(collect("other", Kind::Favorite, |_| Ok(page(1))).is_err());
        assert_eq!(
            collect("sample", Kind::Favorite, |_| Ok(page(1)))
                .unwrap()
                .len(),
            1
        );
        assert!(collect("sample", Kind::Creator, |_| Ok(page(1))).is_err());
        assert!(
            collect("sample", Kind::Favorite, |_| Ok(Page {
                next: true,
                ..page(1)
            }))
            .is_err()
        );
        assert!(!valid(Kind::Favorite, "example/pack/other"));
        assert!(!valid(Kind::Favorite, "../outside"));
    }
}
