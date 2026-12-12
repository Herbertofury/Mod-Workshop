//! Navigation policy shared with the Workshop public-preview host delta.
//! The fixture transport is reserved for a separate, ephemeral local test.
pub fn workshop_public_url(url: &url::Url, fixture: bool) -> bool {
    if url.as_str().len() > 2048
        || !url.username().is_empty()
        || url.password().is_some()
        || url.fragment().is_some()
        || url.query_pairs().any(|(key, v)| {
            key != "id"
                || v.len() > 128
                || !v
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
        })
    {
        return false;
    }
    if fixture {
        return url.scheme() == "http"
            && url.host_str() == Some("127.0.0.1")
            && url.port().is_some()
            && url.path().starts_with("/fixture/");
    }
    let Some(host) = url.domain() else {
        return false;
    };
    if url.scheme() != "https"
        || url.port().is_some()
        || !host.contains('.')
        || host.ends_with('.')
        || host.ends_with(".local")
    {
        return false;
    }
    if ["smutba.se", "open3dlab.com", "sfmlab.com"]
        .iter()
        .any(|private| host == *private || host.ends_with(&format!(".{private}")))
    {
        return false;
    }
    let s = url.path().to_ascii_lowercase();
    !host.split('.').any(|v| {
        matches!(
            v,
            "login" | "auth" | "accounts" | "signin" | "oauth" | "secure" | "idp"
        )
    }) && !s.split('/').any(|v| {
        matches!(
            v,
            "login"
                | "sign-in"
                | "signin"
                | "accounts"
                | "logout"
                | "authenticate"
                | "oauth"
                | "oauth2"
                | "sign_up"
                | "signup"
                | "checkout"
                | "register"
                | "reset-password"
                | "sso"
        )
    })
}
