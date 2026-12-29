//! Optional single-workspace password. For separate users, put a trusted
//! identity provider in front of the service and proxy WebSocket upgrades.
use axum::{
    extract::{Request, State},
    http::{StatusCode, header},
    middleware::Next,
    response::{IntoResponse, Response},
};
use std::sync::Arc;

pub type Access = Option<Arc<str>>;

#[cfg(not(all(windows, feature = "desktop")))]
pub fn from_environment() -> Access {
    std::env::var("JUSTRITE_PASSWORD")
        .ok()
        .filter(|s| !s.is_empty())
        .map(|p| {
            let auth = openssl::base64::encode_block(format!("justrite:{p}").as_bytes());
            format!("Basic {auth}").into()
        })
}
fn matches(given: &[u8], expected: &[u8]) -> bool {
    given.len() == expected.len() && openssl::memcmp::eq(given, expected)
}
pub async fn check(State(password): State<Access>, req: Request, next: Next) -> Response {
    if req.uri().path().starts_with("/api/")
        && req
            .headers()
            .get("sec-fetch-site")
            .is_some_and(|s| s == "cross-site" || s == "same-site")
    {
        return (StatusCode::FORBIDDEN, "Access the API from this workspace.").into_response();
    }
    if let Some(expected) = password
        && !req
            .headers()
            .get(header::AUTHORIZATION)
            .is_some_and(|s| matches(s.as_bytes(), expected.as_bytes()))
    {
        return (
            StatusCode::UNAUTHORIZED,
            [(
                header::WWW_AUTHENTICATE,
                r#"Basic realm="JustRite", charset="UTF-8""#,
            )],
            "Workspace password required.",
        )
            .into_response();
    }
    next.run(req).await
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn requires_full_header() {
        assert!(matches(b"Basic a", b"Basic a"));
        assert!(!matches(b"Basic b", b"Basic a"));
        assert!(!matches(b"Basic", b"Basic a"));
    }
}
