use std::sync::Arc;
use axum::{routing::get, Router};
use axum::http::{StatusCode, HeaderMap, Method};
use axum::response::{Redirect, Html};
use axum::extract::{Path, State};
use sha2::{Digest, Sha256};
use tower_service::Service;
use worker::*;

fn router(env: Env) -> Router {
    Router::new()
        .route("/", get(root))
        .route("/r/{name}", get(redirect))
        .with_state(Arc::new(env))
}

#[event(fetch)]
async fn fetch(
    req: HttpRequest,
    env: Env,
    ctx: Context,
) -> Result<axum::http::Response<axum::body::Body>> {
    let method = req.method().clone();
    let headers = req.headers().clone();
    let host = header(&headers, "host").to_string();
    let ip = header(&headers, "cf-connecting-ip").to_string();
    let user_agent = header(&headers, "user-agent").to_string();
    let country = header(&headers, "cf-ipcountry").to_string();
    let path = req.uri().path().to_string();

    let response = router(env.clone()).call(req).await?;

    if method == Method::GET && (response.status().is_success() || response.status().is_redirection()) {}

    Ok(response)
}

fn destination(name: &str) -> Option<&'static str> {
    match name {
        "github" => Some("https://github.com/joaomjensen"),
        "linkedin" => Some("https://www.linkedin.com/in/joaomjensen"),
        "instagram" => Some("https://www.instagram.com/joaomjensen"),
        _ => None,
    }
}

fn visitor_id(ip: &str, ua: &str, salt: &str) -> String {
    if salt.is_empty() {
        return "unknown".to_string();
    }
    let mut hasher = Sha256::new();
    hasher.update(salt.as_bytes());
    hasher.update(b"|");
    hasher.update(ip.as_bytes());
    hasher.update(b"|");
    hasher.update(ua.as_bytes());
    hex::encode(hasher.finalize())
}

fn header<'a>(headers: &'a HeaderMap, name: &str) -> &'a str {
    headers.get(name).and_then(|v| v.to_str().ok()).unwrap_or("")
}

pub async fn root() -> Html<&'static str> {
    Html(include_str!("../public/index.html"))
}

#[worker::send]
pub async fn redirect(
    State(env): State<Arc<Env>>,
    Path(name): Path<String>,
    headers: HeaderMap,
) -> std::result::Result<Redirect, StatusCode> {
    let url = destination(&name).ok_or(StatusCode::NOT_FOUND)?;

    let country = match header(&headers, "cf-ipcountry") {
        "" => "XX",
        c => c,
    };
    let salt = env
        .secret("HASH_SALT")
        .map(|s| s.to_string())
        .unwrap_or_default();
    let visitor = visitor_id(
        header(&headers, "cf-connecting-ip"),
        header(&headers, "user-agent"),
        &salt,
    );

    let db = env.d1("DB").map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let stmt = db
        .prepare("INSERT INTO clicks (link, visitor_id, country) VALUES (?1, ?2, ?3)")
        .bind(&[name.into(), visitor.into(), country.into()])
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    if let Err(e) = stmt.run().await {
        console_error!("falha ao gravar clique: {e}");
    }

    Ok(Redirect::temporary(url))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_name_has_destination() {
        assert_eq!(destination("github"), Some("https://github.com/joaomjensen"));
    }

    #[test]
    fn unknown_name_is_none() {
        assert_eq!(destination("notexist"), None);
    }

    #[test]
    fn all_social_links_resolve() {
        assert!(destination("linkedin").is_some());
        assert!(destination("instagram").is_some());
    }

    #[test]
    fn name_is_case_sensitive() {
        assert_eq!(destination("GitHub"), None);
    }

    #[test]
    fn same_input_same_visitor() {
        assert_eq!(visitor_id("1.2.3.4", "ua", "s"), visitor_id("1.2.3.4", "ua", "s"));
    }

    #[test]
    fn different_ip_different_visitor() {
        assert_ne!(visitor_id("1.2.3.4", "ua", "s"), visitor_id("1.2.3.5", "ua", "s"));
    }

    #[test]
    fn ip_is_not_in_output() {
        assert!(!visitor_id("1.2.3.4", "ua", "s").contains("1.2.3.4"));
    }

    #[test]
    fn empty_salt_is_unknown() {
        assert_eq!(visitor_id("1.2.3.4", "ua", ""), "unknown");
    }
}