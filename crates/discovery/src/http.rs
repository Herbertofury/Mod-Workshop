//! HTTP binding for the public provider contract. Never accepts credentials or
//! arbitrary target origins from users, JSON metadata or redirects.
use crate::{Result, Source};
use reqwest::{
    StatusCode, Url,
    blocking::{Client, Response},
    header,
};
use std::{
    collections::HashMap,
    io::Read,
    sync::{Mutex, OnceLock},
    time::{Duration, Instant, SystemTime},
};

pub(super) const JSON_LIMIT: u64 = 16 << 20;
const USER_AGENT: &str = concat!(
    "ModWorkshop/",
    env!("CARGO_PKG_VERSION"),
    " (+https://github.com/Herbertofury/Mod-Workshop)"
);

pub(super) fn client() -> Result<&'static Client> {
    static HTTP: OnceLock<Result<Client>> = OnceLock::new();
    HTTP.get_or_init(|| {
        Client::builder()
            .user_agent(USER_AGENT)
            .https_only(true)
            .redirect(reqwest::redirect::Policy::none())
            .referer(false)
            .connect_timeout(Duration::from_secs(7))
            .timeout(Duration::from_secs(20))
            .pool_idle_timeout(Duration::from_secs(30))
            .pool_max_idle_per_host(4)
            .build()
            .map_err(|_| "Unable to initialize HTTPS".to_owned())
    })
    .as_ref()
    .map_err(Clone::clone)
}

pub(super) fn clean_url(raw: &str) -> Result<Url> {
    let path = raw.split('?').next().unwrap_or_default();
    if raw.len() > 2048
        || raw.bytes().any(|b| b <= 32 || b == b'\\' || b == 127)
        || path.split('/').any(|part| matches!(part, "." | ".."))
        || path.as_bytes().windows(3).any(|part| {
            part.eq_ignore_ascii_case(b"%2e")
                || part.eq_ignore_ascii_case(b"%2f")
                || part.eq_ignore_ascii_case(b"%5c")
        })
        || raw.contains('@')
    {
        return Err("Invalid public URL".into());
    }
    let url = Url::parse(raw).map_err(|_| "Invalid public URL")?;
    if url.scheme() != "https"
        || url.host_str().is_none()
        || !url.username().is_empty()
        || url.password().is_some()
        || url.port().is_some()
        || url.fragment().is_some()
    {
        return Err("Expected an HTTPS public URL without credentials".into());
    }
    Ok(url)
}

pub(super) const REQUEST_TIMEOUT: &str = "Source request timed out";

pub(super) fn request_error(e: reqwest::Error) -> String {
    // reqwest errors ordinarily include the full URL. Signed locations must
    // stay within the local HTTP operation, even on failures.
    if e.is_timeout() {
        REQUEST_TIMEOUT
    } else if e.is_connect() {
        "Cannot connect to source using HTTPS"
    } else {
        "Source request failed"
    }
    .into()
}

fn retry_seconds(value: &str) -> Option<u64> {
    value.parse::<u32>().ok().map(u64::from).or_else(|| {
        httpdate::parse_http_date(value).ok().map(|deadline| {
            deadline
                .duration_since(SystemTime::now())
                .unwrap_or_default()
                .as_secs()
                .saturating_add(1)
        })
    })
}

static COOLDOWNS: OnceLock<Mutex<HashMap<Source, Instant>>> = OnceLock::new();

pub(super) fn allowed(source: Source) -> Result<()> {
    if let Some(delay) = COOLDOWNS
        .get_or_init(Default::default)
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .get(&source)
        .and_then(|until| until.checked_duration_since(Instant::now()))
    {
        return Err(format!(
            "Source rate limited. Retry in {} s",
            delay.as_secs() + 1
        ));
    }
    Ok(())
}

pub(super) fn status_error(source: Source, response: &Response) -> String {
    let code = response.status();
    let headers = response.headers();
    let exhausted = code == StatusCode::FORBIDDEN
        && response.url().host_str() == Some("api.github.com")
        && headers
            .get("x-ratelimit-remaining")
            .is_some_and(|v| v == "0");
    if code == StatusCode::TOO_MANY_REQUESTS
        || exhausted
        || headers.contains_key(header::RETRY_AFTER)
    {
        let reset = if exhausted {
            headers
                .get("x-ratelimit-reset")
                .and_then(|v| v.to_str().ok())
                .and_then(|v| v.parse::<u64>().ok())
                .map(|epoch| epoch.saturating_sub(crate::now()).saturating_add(1))
        } else {
            None
        };
        let wait = headers
            .get(header::RETRY_AFTER)
            .and_then(|v| v.to_str().ok())
            .and_then(retry_seconds)
            .max(reset)
            .unwrap_or(60)
            .max(1);
        if let Some(deadline) = Instant::now().checked_add(Duration::from_secs(wait)) {
            let mut delays = COOLDOWNS
                .get_or_init(Default::default)
                .lock()
                .unwrap_or_else(|e| e.into_inner());
            delays
                .entry(source)
                .and_modify(|old| *old = (*old).max(deadline))
                .or_insert(deadline);
        }
        return if code.is_success() {
            format!("Source temporarily busy. Retry in {wait} s")
        } else {
            format!("HTTP {}. Retry in {wait} s", code.as_u16())
        };
    }
    match code.as_u16() {
        401 | 403 => format!(
            "HTTP {}. Source requires access review in the browser",
            code.as_u16()
        ),
        404 => "Asset or file unavailable (HTTP 404)".into(),
        300..=399 => "Unexpected redirect. Reopen the listing to confirm the source".into(),
        _ => format!("Unexpected HTTP {}", code.as_u16()),
    }
}

pub(super) fn bounded_bytes(response: Response, max: u64) -> Result<Vec<u8>> {
    if response.content_length().is_some_and(|n| n > max) {
        return Err("Source response exceeds size limit".into());
    }
    let mut bytes = Vec::new();
    response
        .take(max + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| "Incomplete source response")?;
    if bytes.len() as u64 > max {
        return Err("Source response exceeds size limit".into());
    }
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn no_authority_or_secret_in_urls() {
        for url in [
            "http://example.org/a",
            "https://user:pass@example.org/a",
            "file:///foo",
            "https://example.org:80/a",
            "https://example.org/a/../x",
            "https://example.org/a/%2E%2e/x",
            "https://example.org/a/%2F/x",
            "https://example.org/a/%5c/x",
            "https://example.org/a/..",
            "https://example.org/a#token",
            "https://example.org\\@example.com/path",
        ] {
            assert!(clean_url(url).is_err(), "{url}");
        }
        assert!(clean_url("https://example.org/simple").is_ok());
    }
    #[test]
    fn parses_retry_after() {
        assert_eq!(retry_seconds("15"), Some(15));
        assert_eq!(retry_seconds("NaN"), None);
        assert_eq!(retry_seconds("Fri, 01 Jan 2021 00:00:01 GMT"), Some(1));
    }
}
