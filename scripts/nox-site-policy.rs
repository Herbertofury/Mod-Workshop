//! Account navigation stays in a dedicated native browser. Normal site
//! resources go through Noxviola's own verified network blocker alone.
//! The separate local qualification process never contacts external hosts.
use std::sync::{
    OnceLock,
    atomic::{AtomicBool, Ordering},
};
use url::Url;
static SITE: OnceLock<(Url, bool)> = OnceLock::new();
static BLOCKED: AtomicBool = AtomicBool::new(false);
static FILTERING: AtomicBool = AtomicBool::new(true);

pub fn set_site(start: Url, local_test: bool) -> bool {
    SITE.set((start, local_test)).is_ok()
}
pub fn site_blocked() -> bool {
    BLOCKED.swap(false, Ordering::Relaxed)
}
pub fn filtering() -> bool {
    FILTERING.load(Ordering::Relaxed)
}
pub fn set_filtering(on: bool) {
    FILTERING.store(on, Ordering::Relaxed)
}
fn fixture_page(start: &Url, page: &Url) -> bool {
    page.origin() == start.origin() && page.path().starts_with("/fixture/")
}
fn supports_navigation(start: &Url, page: &Url, fixture: bool) -> bool {
    page.username().is_empty()
        && page.password().is_none()
        && if fixture {
            fixture_page(start, page)
        } else {
            page.scheme() == "https" && page.host().is_some()
        }
}
pub fn site_navigation(url: &Url) -> bool {
    let Some((start, fixture)) = SITE.get() else {
        return true;
    };
    let ok = supports_navigation(start, url, *fixture);
    if !ok {
        BLOCKED.store(true, Ordering::Relaxed);
    }
    ok
}
pub(crate) fn outside_fixture(url: &Url) -> bool {
    matches!(SITE.get(), Some((start,true)) if !fixture_page(start,url))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn account_links_use_https_and_local_checks_remain_local() {
        let start = Url::parse("https://assets.example/").unwrap();
        for v in [
            "https://assets.example/path?q=word#abc",
            "https://accounts.example/login/",
            "https://cdn.example/app.js",
        ] {
            let u = Url::parse(v).unwrap();
            assert!(supports_navigation(&start, &u, false));
            assert!(!outside_fixture(&u));
        }
        for v in [
            "http://assets.example/",
            "file:///example",
            "data:text/plain,x",
            "https://user@assets.example/",
        ] {
            assert!(!supports_navigation(&start, &Url::parse(v).unwrap(), false));
        }
        let fixture = Url::parse("http://127.0.0.1:1234/fixture/a").unwrap();
        assert!(!supports_navigation(&fixture, &start, true));
        assert!(supports_navigation(&fixture, &fixture, true));
    }
}
