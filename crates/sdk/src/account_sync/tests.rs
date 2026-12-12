//! Public synthetic labels only. No physical CLI or network is used by these writes.
use super::*;
use serde_json::json;
use std::cell::{Cell, RefCell};

const USER: &str = "example-user";
const REPO: &str = "Example/Scenes";
const PERSON: &str = "Example-Artist";
const T: u64 = 1_900_000_000;
fn time() -> Result<u64> {
    Ok(T)
}
fn target(action: Action) -> &'static str {
    if action.kind() == Kind::Creator {
        PERSON
    } else {
        REPO
    }
}
fn observation(action: Action, current: bool) -> Observation {
    Observation {
        login: USER.into(),
        target: target(action).into(),
        viewer_id: "U_viewer1".into(),
        target_id: "I_123".into(),
        current,
    }
}
struct Local {
    state: RefCell<Observation>,
    submitted: Cell<usize>,
    ready: bool,
    ack: bool,
    changed: bool,
    lose_identity: bool,
}
impl Local {
    fn new(action: Action) -> Self {
        Self {
            state: RefCell::new(observation(action, !action.desired())),
            submitted: Cell::new(0),
            ready: true,
            ack: true,
            changed: true,
            lose_identity: false,
        }
    }
    fn plan(&self, action: Action) -> Plan {
        prepare(self, USER, action, target(action), time).unwrap()
    }
}
impl Provider for Local {
    fn read(&self, _: &str, _: Action, _: &str) -> Result<Observation> {
        Ok(self.state.borrow().clone())
    }
    fn confirm_profile(&self, login: &str) -> Result<()> {
        if self.ready && login == USER {
            Ok(())
        } else {
            Err(PROFILE.into())
        }
    }
    fn submit(&self, plan: &Plan, target_id: &str) -> Result<()> {
        self.submitted.set(self.submitted.get() + 1);
        let mut row = self.state.borrow_mut();
        assert_eq!(row.target_id, target_id);
        assert_eq!(row.login, plan.login);
        assert_eq!(row.target, plan.target);
        if self.changed {
            row.current = plan.desired
        }
        if self.lose_identity {
            row.viewer_id = "U_replacement".into()
        }
        if self.ack {
            Ok(())
        } else {
            Err(UNVERIFIED.into())
        }
    }
}
#[test]
fn all_four_public_actions_are_single_target_and_replays_are_idempotent() {
    for (action, op, key) in [
        (Action::Star, "addStar", "starrableId"),
        (Action::Unstar, "removeStar", "starrableId"),
        (Action::Follow, "followUser", "userId"),
        (Action::Unfollow, "unfollowUser", "userId"),
    ] {
        let source = Local::new(action);
        let t = tempfile::tempdir().unwrap();
        let root = t.path();
        let store = Store::open(root, "github", USER).unwrap();
        let other = Store::open(root, "github", "other-user").unwrap();
        let entry = link(action.kind(), target(action));
        if !action.desired() {
            store.snapshot(vec![entry.clone()]).unwrap();
            store.unsave(action.kind(), &entry.id).unwrap();
        } else {
            store.save(entry.clone()).unwrap();
        }
        let original = source.plan(action);
        let encoded = serde_json::to_string(&original).unwrap();
        let plan: Plan = serde_json::from_str(&encoded).unwrap();
        assert_eq!(plan, original);
        assert_eq!(plan.expires_at, T + 300);
        assert_eq!(action.to_string().parse::<Action>().unwrap(), action);
        assert!(!encoded.contains("U_viewer1") && !encoded.contains("I_123"));
        let body = operation(action);
        assert!(body.contains(&format!("change:{op}(input:")));
        assert!(body.contains(&format!("{key}:$id")));
        assert_eq!(body.matches("change:").count(), 1);
        assert!(!body.contains(&plan.target));
        let run = || commit(&source, root, &plan, &plan.fingerprint, time).unwrap();
        let receipt = run();
        assert!(
            receipt.submitted
                && receipt.acknowledged
                && receipt.changed
                && receipt.verified
                && receipt.local_updated
        );
        let current = store.list().unwrap();
        assert_eq!(current.len(), 1);
        assert_eq!(current[0].entry, entry);
        assert_eq!(current[0].remote, Some(action.desired()));
        assert_eq!(current[0].saved, action.desired());
        assert!(!current[0].pending && !current[0].conflict);
        let repeated = run();
        assert!(
            repeated.verified && !repeated.submitted && !repeated.changed && repeated.local_updated
        );
        assert_eq!(source.submitted.get(), 1);
        assert_eq!(current, store.list().unwrap());
        assert!(other.list().unwrap().is_empty());
    }
}
#[test]
fn wrong_confirmation_expiry_profile_drift_and_replaced_target_never_submit() {
    let mut source = Local::new(Action::Star);
    let t = tempfile::tempdir().unwrap();
    let root = t.path();
    let plan = source.plan(Action::Star);
    assert!(commit(&source, root, &plan, "other", time).is_err());
    for ts in [T - 1, T + 300, T + 10000] {
        assert!(commit(&source, root, &plan, &plan.fingerprint, || Ok(ts)).is_err())
    }
    let mut changed = plan.clone();
    changed.target = "Other/Scenes".into();
    assert!(commit(&source, root, &changed, &plan.fingerprint, time).is_err());
    changed = plan.clone();
    changed.current = !changed.current;
    assert!(commit(&source, root, &changed, &plan.fingerprint, time).is_err());
    source.state.borrow_mut().viewer_id = "U_other".into();
    assert!(commit(&source, root, &plan, &plan.fingerprint, time).is_err());
    source.state.borrow_mut().viewer_id = "U_viewer1".into();
    source.state.borrow_mut().target_id = "I_recreated".into();
    assert!(commit(&source, root, &plan, &plan.fingerprint, time).is_err());
    source.state.borrow_mut().target_id = "I_123".into();
    let i = Cell::new(T);
    assert!(
        commit(&source, root, &plan, &plan.fingerprint, || Ok(
            i.replace(T + 301)
        ))
        .is_err()
    );
    source.ready = false;
    assert!(commit(&source, root, &plan, &plan.fingerprint, time).is_err());
    assert_eq!(source.submitted.get(), 0);
}

#[test]
fn no_op_review_cannot_later_become_a_remote_change() {
    let source = Local::new(Action::Star);
    source.state.borrow_mut().current = true;
    let no_op = source.plan(Action::Star);
    assert_eq!(no_op.current, no_op.desired);
    source.state.borrow_mut().current = false;
    let t = tempfile::tempdir().unwrap();
    assert!(commit(&source, t.path(), &no_op, &no_op.fingerprint, time).is_err());
    assert_eq!(source.submitted.get(), 0);
}
#[test]
fn uncertain_submission_requires_a_fresh_observation_and_never_retries() {
    for (ack, changed, lose_identity, verified) in [
        (false, false, false, false),
        (false, true, false, true),
        (true, true, true, false),
        (true, false, false, false),
    ] {
        let mut provider = Local::new(Action::Follow);
        provider.ack = ack;
        provider.changed = changed;
        provider.lose_identity = lose_identity;
        let t = tempfile::tempdir().unwrap();
        let plan = provider.plan(Action::Follow);
        let receipt = commit(&provider, t.path(), &plan, &plan.fingerprint, time).unwrap();
        assert_eq!(receipt.verified, verified);
        assert_eq!(receipt.acknowledged, ack);
        assert_eq!(receipt.changed, verified);
        assert_eq!(receipt.local_updated, verified);
        assert_eq!(provider.submitted.get(), 1);
        assert_eq!(
            Store::open(t.path(), "github", USER)
                .unwrap()
                .list()
                .unwrap()
                .len(),
            usize::from(verified)
        );
    }
}
#[test]
fn overlapping_clients_submit_once_even_if_the_outcome_is_unknown() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let source = Local::new(Action::Follow);
    let plan = source.plan(Action::Follow);
    let barrier = std::sync::Barrier::new(6);
    let attempts = std::thread::scope(|scope| {
        let workers = (0..6)
            .map(|_| {
                scope.spawn(|| {
                    let mut p = Local::new(Action::Follow);
                    p.ack = false;
                    p.changed = false;
                    barrier.wait();
                    if let Ok(receipt) = commit(&p, root, &plan, &plan.fingerprint, time) {
                        assert!(!receipt.verified);
                    }
                    p.submitted.get()
                })
            })
            .collect::<Vec<_>>();
        workers
            .into_iter()
            .map(|w| w.join().unwrap())
            .sum::<usize>()
    });
    assert_eq!(attempts, 1);
    assert!(commit(&source, root, &plan, &plan.fingerprint, time).is_err());
    assert_eq!(source.submitted.get(), 0);
    let path = root.join(".modworkshop/follows/github-attempts-v1.json");
    let receipts = || serde_json::from_slice::<Value>(&std::fs::read(&path).unwrap()).unwrap();
    assert_eq!(receipts(), json!({(plan.fingerprint):T+300}));
    let later = || Ok(T + 301);
    let fresh = prepare(&source, USER, Action::Follow, PERSON, later).unwrap();
    assert!(
        commit(&source, root, &fresh, &fresh.fingerprint, later)
            .unwrap()
            .verified
    );
    assert_eq!(receipts(), json!({(fresh.fingerprint):T+601}));
}

#[test]
fn unreadable_attempt_history_fails_before_a_remote_request() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let source = Local::new(Action::Star);
    let plan = source.plan(Action::Star);
    Store::open(root, "github", USER).unwrap();
    let file = root.join(".modworkshop/follows/github-attempts-v1.json");
    for invalid in [
        b"{".to_vec(),
        b"{\"unexpected-key\":1}".to_vec(),
        vec![b' '; 65_537],
    ] {
        std::fs::write(&file, &invalid).unwrap();
        assert!(commit(&source, root, &plan, &plan.fingerprint, time).is_err());
        assert_eq!(std::fs::read(&file).unwrap(), invalid);
    }
    assert_eq!(source.submitted.get(), 0);
}

#[test]
fn local_removal_conflicts_are_preserved_for_review() {
    let provider = Local::new(Action::Unstar);
    let t = tempfile::tempdir().unwrap();
    let plan = provider.plan(Action::Unstar);
    let store = Store::open(t.path(), "github", USER).unwrap();
    let original = link(Kind::Favorite, REPO);
    store.snapshot(vec![original.clone()]).unwrap();
    let receipt = commit(&provider, t.path(), &plan, &plan.fingerprint, time).unwrap();
    assert!(receipt.verified && receipt.local_updated && receipt.note.contains("Review retained"));
    let row = store.list().unwrap().remove(0);
    assert!(row.saved && row.conflict);
    assert_eq!(row.entry, original);
    assert_eq!(row.remote, Some(false));
}
#[test]
fn projected_api_rejects_private_renamed_malformed_or_wrong_users() {
    for input in [
        "",
        REPO,
        "--host",
        "evil/user/other",
        "https://github.com/Example/Scenes",
        "a/b?test",
        "a/../b",
    ] {
        assert!(check(USER, Action::Follow, input).is_err())
    }
    for input in [
        "",
        "name",
        "--host/name",
        "evil/user/other",
        "https://github.com/Example/Scenes",
        "a/b?test",
        "a/../b",
        "a/example.git",
    ] {
        assert!(check(USER, Action::Star, input).is_err())
    }
    assert!(check(USER, Action::Follow, USER).is_err());
    let mut r = json!({"data":{"viewer":{"id":"U1","login":USER},"target":{"name":REPO,"visibility":"PUBLIC","id":"R1","current":false}}});
    let parse = |r: &Value| observed(USER, Action::Star, REPO, &serde_json::to_vec(r).unwrap());
    assert!(parse(&r).is_ok());
    for visibility in ["PRIVATE", "INTERNAL", ""] {
        r["data"]["target"]["visibility"] = json!(visibility);
        assert!(parse(&r).is_err())
    }
    r["data"]["target"]["visibility"] = json!("PUBLIC");
    r["data"]["target"]["name"] = json!("Renamed/Name");
    assert!(parse(&r).is_err());
    r["data"]["target"]["name"] = json!(REPO);
    r["data"]["viewer"]["login"] = json!("other");
    assert!(parse(&r).is_err());
    r["data"]["viewer"]["login"] = json!(USER);
    r["errors"] = json!([{"message":"excluded diagnostic"}]);
    assert!(!parse(&r).err().unwrap().contains("excluded diagnostic"));
    let mut u = json!({"data":{"viewer":{"id":"U1","login":USER},"target":{"name":PERSON,"id":"U2","current":false,"viewerCanFollow":true,"isViewer":false}}});
    let parse = |r: &Value| {
        observed(
            USER,
            Action::Follow,
            PERSON,
            &serde_json::to_vec(r).unwrap(),
        )
    };
    assert!(parse(&u).is_ok());
    u["data"]["target"]["viewerCanFollow"] = json!(false);
    assert!(parse(&u).is_err());
}
#[test]
fn provider_acknowledgement_checks_request_identity_and_state() {
    let plan = Local::new(Action::Star).plan(Action::Star);
    let good = json!({"data":{"change":{"clientMutationId":plan.fingerprint,"target":{"id":"R1","current":true}}}});
    let parse = |r: &Value| acknowledgement(&plan, "R1", &serde_json::to_vec(r).unwrap());
    assert!(parse(&good).is_ok());
    for path in [
        "/data/change/clientMutationId",
        "/data/change/target/id",
        "/data/change/target/current",
    ] {
        let mut changed = good.clone();
        *changed.pointer_mut(path).unwrap() = Value::Null;
        assert!(parse(&changed).is_err());
    }
}
