use std::sync::Arc;
use axum::{routing::get, Router};
use axum::http::{StatusCode, HeaderMap};
use axum::response::{Redirect, Html};
use axum::extract::{Path, State};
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
    _ctx: Context,
) -> Result<axum::http::Response<axum::body::Body>> {
    Ok(router(env).call(req).await?)
}

fn destination(name: &str) -> Option<&'static str> {
    match name {
        "github" => Some("https://github.com/joaomjensen"),
        "linkedin" => Some("https://www.linkedin.com/in/joaomjensen"),
        "instagram" => Some("https://www.instagram.com/joaomjensen"),
        _ => None,
    }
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

    let country = headers
        .get("cf-ipcountry")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("XX");

    let db = env.d1("DB").map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let stmt = db
        .prepare("INSERT INTO clicks (link, visitor_id, country) VALUES (?1, ?2, ?3)")
        .bind(&[name.into(), "anon".into(), country.into()])
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let _ = stmt.run().await; // se a contagem falhar, o visitante ainda é redirecionado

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
}