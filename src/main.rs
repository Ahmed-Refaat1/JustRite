//! JustRite is a single, trusted workspace. Put it behind authentication for network use.
#![cfg_attr(all(windows, feature = "desktop"), windows_subsystem = "windows")]
mod access;
#[cfg(all(windows, feature = "desktop"))]
mod desktop;
mod pdf;
mod signature;
mod tools;
mod workspace;

use anyhow::{Context, Result};
use axum::{
    Json, Router,
    extract::{DefaultBodyLimit, Multipart, State},
    http::{HeaderValue, StatusCode, header},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use std::{path::PathBuf, sync::Arc};
use tower_http::{services::ServeDir, set_header::SetResponseHeaderLayer};
use workspace::Workspace;

struct Failure(anyhow::Error);
impl<E: Into<anyhow::Error>> From<E> for Failure {
    fn from(error: E) -> Self {
        Self(error.into())
    }
}
impl IntoResponse for Failure {
    fn into_response(self) -> Response {
        let message = format!("{:#}", self.0);
        let code = if message.starts_with("Conflict") {
            StatusCode::CONFLICT
        } else if message.starts_with("File not found") {
            StatusCode::NOT_FOUND
        } else {
            StatusCode::BAD_REQUEST
        };
        (code, Json(serde_json::json!({"error":message}))).into_response()
    }
}
type Api<T> = Result<T, Failure>;
type App = Arc<Workspace>;

async fn run(State(ws): State<App>, mut form: Multipart) -> Api<Response> {
    let permit = ws
        .limit
        .clone()
        .try_acquire_owned()
        .context("The processor is busy. Try again shortly.")?;
    let mut job = tools::Job::new()?;
    while let Some(field) = form.next_field().await? {
        match field.name().unwrap_or_default() {
            "files" => {
                let name = field.file_name().unwrap_or("document.pdf").to_string();
                let data = field.bytes().await?;
                job.add(&name, &data)?;
            }
            "steps" => job.steps = serde_json::from_str(&field.text().await?)?,
            "batch" => job.batch = field.text().await? == "true",
            _ => {}
        }
    }
    let output = tokio::task::spawn_blocking(move || {
        let _permit = permit;
        job.run()
    })
    .await??;
    let mime = match output.extension.as_str() {
        "pdf" => "application/pdf",
        "zip" => "application/zip",
        "txt" => "text/plain; charset=utf-8",
        "json" => "application/json",
        "csv" => "text/csv",
        "jpg" => "image/jpeg",
        "png" => "image/png",
        _ => "application/octet-stream",
    };
    Ok((
        [
            (header::CONTENT_TYPE, mime),
            (
                header::CONTENT_DISPOSITION,
                &format!(r#"attachment; filename="{}""#, output.name()),
            ),
        ],
        output.bytes,
    )
        .into_response())
}

#[cfg(all(windows, feature = "desktop"))]
fn main() {
    desktop::main();
}

#[cfg(not(all(windows, feature = "desktop")))]
#[tokio::main]
async fn main() -> Result<()> {
    let root = PathBuf::from(std::env::var("JUSTRITE_DATA").unwrap_or_else(|_| ".justrite".into()));
    let address = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "127.0.0.1:3000".into());
    let ws = Arc::new(Workspace::open(root)?);
    let app = router(ws, "web/dist".into(), access::from_environment());
    anyhow::ensure!(
        PathBuf::from("web/dist/index.html").is_file(),
        "Build the browser client in web/ first (npm ci && npm run build)"
    );
    let socket = tokio::net::TcpListener::bind(&address).await?;
    println!("JustRite listening on http://{address}");
    axum::serve(socket, app).await?;
    Ok(())
}

fn router(ws: App, assets: PathBuf, access: access::Access) -> Router {
    Router::new()
        .route("/api/health", get(|| async { "JustRite" }))
        .route("/api/files", get(workspace::list).post(workspace::create))
        .route(
            "/api/files/{id}",
            get(workspace::read)
                .patch(workspace::patch)
                .put(workspace::save)
                .delete(workspace::delete),
        )
        .route(
            "/api/files/{id}/thumbnail",
            get(workspace::thumb).put(workspace::put_thumb),
        )
        .route("/api/live/{id}", get(workspace::subscribe))
        .route("/api/process", post(run))
        .layer(DefaultBodyLimit::max(128 * 1024 * 1024))
        .layer(SetResponseHeaderLayer::if_not_present(
            header::CACHE_CONTROL,
            HeaderValue::from_static("no-store"),
        ))
        .fallback_service(ServeDir::new(assets))
        .layer(SetResponseHeaderLayer::if_not_present(
            header::X_CONTENT_TYPE_OPTIONS,
            HeaderValue::from_static("nosniff"),
        ))
        .layer(SetResponseHeaderLayer::if_not_present(
            header::REFERRER_POLICY,
            HeaderValue::from_static("no-referrer"),
        ))
        .layer(axum::middleware::from_fn_with_state(access, access::check))
        .with_state(ws)
}
