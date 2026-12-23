use axum::{routing::get, Router, extract::Path, http::StatusCode, response::Redirect, response::Html};
use tower_service::Service;
use worker::*;

fn router() -> Router {
    Router::new()
    .route("/", get(root))
    .route("/r/{name}", get(redirect))
}

#[event(fetch)]
async fn fetch(
    req: HttpRequest,
    _env: Env,
    _ctx: Context,
) -> Result<axum::http::Response<axum::body::Body>> {
    Ok(router().call(req).await?)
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

pub async fn redirect(Path(name): Path<String>) -> std::result::Result<Redirect, StatusCode> {
    destination(&name).map(Redirect::temporary).ok_or(StatusCode::NOT_FOUND)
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