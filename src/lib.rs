use axum::extract::Path;
use axum::http::{HeaderMap, Method, StatusCode};
use axum::response::{Html, Redirect};
use axum::{routing::get, Router};
use sha2::{Digest, Sha256};
use tower_service::Service;
use worker::wasm_bindgen::JsValue;
use worker::*;

fn router() -> Router {
    Router::new()
        .route("/", get(root))
        .route("/r/{name}", get(redirect))
}

fn header<'a>(headers: &'a HeaderMap, name: &str) -> &'a str {
    headers
        .get(name)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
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

/// Trechos (em minúsculas) de user-agents de crawlers, previews de link e scripts.
const BOT_MARKERS: &[&str] = &[
    "bot",
    "crawler",
    "spider",
    "slurp",
    "facebookexternalhit",
    "facebookcatalog",
    "meta-externalagent",
    "whatsapp",
    "bingpreview",
    "headlesschrome",
    "curl/",
    "wget/",
    "python-requests",
    "go-http-client",
];

/// Filtra só os bots que se identificam; user-agent vazio também conta como bot.
fn is_bot(ua: &str) -> bool {
    // "Cubot" é uma marca de celular, não um bot
    let ua = ua.to_ascii_lowercase().replace("cubot", "");
    ua.trim().is_empty() || BOT_MARKERS.iter().any(|marker| ua.contains(marker))
}

fn should_record(method: &Method, status: StatusCode, ua: &str) -> bool {
    method == Method::GET && (status.is_success() || status.is_redirection()) && !is_bot(ua)
}

struct Visit {
    host: String,
    path: String,
    visitor_id: String,
    country: Option<String>,
}

async fn write_visit(env: &Env, visit: Visit) -> Result<()> {
    // None viraria `undefined`, que o D1 rejeita; por isso o NULL explícito
    let country = visit.country.map_or(JsValue::NULL, JsValue::from);

    env.d1("DB")?
        .prepare("INSERT INTO visits (host, path, visitor_id, country) VALUES (?1, ?2, ?3, ?4)")
        .bind(&[
            visit.host.into(),
            visit.path.into(),
            visit.visitor_id.into(),
            country,
        ])?
        .run()
        .await?;
    Ok(())
}

fn hash_salt(env: &Env) -> String {
    let salt = env
        .secret("HASH_SALT")
        .map(|s| s.to_string())
        .unwrap_or_default();
    if salt.is_empty() {
        console_error!("HASH_SALT não configurado: visitante será gravado como \"unknown\"");
    }
    salt
}

#[event(fetch)]
async fn fetch(
    req: HttpRequest,
    env: Env,
    ctx: Context,
) -> Result<axum::http::Response<axum::body::Body>> {
    let method = req.method().clone();
    let headers = req.headers().clone();
    let path = req.uri().path().to_string();

    let response = router().call(req).await?;

    let ua = header(&headers, "user-agent");
    if should_record(&method, response.status(), ua) {
        let country = header(&headers, "cf-ipcountry");
        let visit = Visit {
            host: header(&headers, "host").to_string(),
            path,
            visitor_id: visitor_id(header(&headers, "cf-connecting-ip"), ua, &hash_salt(&env)),
            country: (!country.is_empty()).then(|| country.to_string()),
        };
        ctx.wait_until(async move {
            if let Err(e) = write_visit(&env, visit).await {
                console_error!("falha ao gravar visita: {e}");
            }
        });
    }

    Ok(response)
}

async fn root() -> Html<&'static str> {
    Html(include_str!("../public/index.html"))
}

fn destination(name: &str) -> Option<&'static str> {
    match name {
        "github" => Some("https://github.com/joaomjensen"),
        "linkedin" => Some("https://www.linkedin.com/in/joaomjensen"),
        "instagram" => Some("https://www.instagram.com/joaomjensen"),
        _ => None,
    }
}

async fn redirect(Path(name): Path<String>) -> std::result::Result<Redirect, StatusCode> {
    let url = destination(&name).ok_or(StatusCode::NOT_FOUND)?;
    Ok(Redirect::temporary(url))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_name_has_destination() {
        assert_eq!(
            destination("github"),
            Some("https://github.com/joaomjensen")
        );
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
        assert_eq!(
            visitor_id("1.2.3.4", "ua", "s"),
            visitor_id("1.2.3.4", "ua", "s")
        );
    }

    #[test]
    fn different_ip_different_visitor() {
        assert_ne!(
            visitor_id("1.2.3.4", "ua", "s"),
            visitor_id("1.2.3.5", "ua", "s")
        );
    }

    #[test]
    fn ip_is_not_in_output() {
        assert!(!visitor_id("1.2.3.4", "ua", "s").contains("1.2.3.4"));
    }

    #[test]
    fn empty_salt_is_unknown() {
        assert_eq!(visitor_id("1.2.3.4", "ua", ""), "unknown");
    }

    const BROWSER: &str = "Mozilla/5.0 (X11; Linux x86_64; rv:140.0) Gecko/20100101 Firefox/140.0";

    #[test]
    fn records_successful_and_redirected_gets() {
        assert!(should_record(&Method::GET, StatusCode::OK, BROWSER));
        assert!(should_record(
            &Method::GET,
            StatusCode::TEMPORARY_REDIRECT,
            BROWSER
        ));
    }

    #[test]
    fn does_not_record_other_methods_or_errors() {
        assert!(!should_record(&Method::HEAD, StatusCode::OK, BROWSER));
        assert!(!should_record(&Method::GET, StatusCode::NOT_FOUND, BROWSER));
    }

    #[test]
    fn does_not_record_bots() {
        for ua in [
            "Mozilla/5.0 (compatible; Googlebot/2.1; +http://www.google.com/bot.html)",
            "LinkedInBot/1.0 (compatible; Mozilla/5.0)",
            "WhatsApp/2.23.20.0",
            "facebookexternalhit/1.1",
            "curl/8.5.0",
            "",
        ] {
            assert!(!should_record(&Method::GET, StatusCode::OK, ua), "{ua}");
        }
    }

    #[test]
    fn cubot_phone_is_not_a_bot() {
        assert!(!is_bot(
            "Mozilla/5.0 (Linux; Android 13; CUBOT P80) Chrome/120.0 Mobile Safari/537.36"
        ));
    }
}
