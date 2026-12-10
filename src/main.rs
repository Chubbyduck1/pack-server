mod analytics;
mod config;
mod console;
mod crypto;
mod pack;
mod state;
mod utils;

use crate::config::{CONFIG_PATH, load_config};
use crate::console::console;
use crate::state::AppState;
use axum::extract::{ConnectInfo, Path, Request, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::{Router, routing::get};
use std::net::SocketAddr;
use std::sync::{Arc, RwLock};
use tower::ServiceExt;
use tower_http::services::ServeFile;
use tower_http::trace::{DefaultOnResponse, TraceLayer};
use tracing::Level;
use tracing_subscriber::fmt::time::ChronoLocal;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    #[cfg(debug_assertions)]
    {
        std::fs::create_dir_all("target/run")?;
        std::env::set_current_dir("target/run")?;
    }

    tracing_subscriber::fmt()
        .with_timer(ChronoLocal::new("%Y/%m/%d %H:%M:%S".into()))
        .with_target(false)
        .init();

    let config = load_config(CONFIG_PATH)?;

    let state = AppState {
        config: Arc::new(RwLock::new(config)),
        packs: Arc::default(),
    };
    state.reload("loaded").await?;
    analytics::start();

    let console_state = state.clone();
    tokio::task::spawn_blocking(move || console(console_state));

    let port = state
        .config
        .read()
        .map_err(|_| std::io::Error::other("config lock poisoned"))?
        .port;
    let address = format!("0.0.0.0:{port}");

    let listener = tokio::net::TcpListener::bind(address.clone()).await?;
    let app = Router::new()
        .route("/health", get(|| async { "OK" }))
        .route("/pack/{pack}", get(pack_request))
        .layer(TraceLayer::new_for_http().on_response(DefaultOnResponse::new().level(Level::INFO)))
        .with_state(state);
    axum::serve(
        listener,
        app.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .await?;

    tracing::info!("Listening on {address}");
    Ok(())
}

async fn pack_request(
    State(state): State<AppState>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    Path(pack): Path<String>,
    req: Request,
) -> Response {
    let hash = pack.strip_suffix(".zip");
    let ip_header = state.config.read().unwrap().ip_header.clone();
    let mut record = analytics::Record::new(hash.unwrap_or(&pack), addr, req.headers(), &ip_header);

    let found = match hash {
        Some(hash) => state
            .packs
            .read()
            .await
            .get(hash)
            .map(|p| (p.path.clone(), p.name.clone(), p.uuid.clone())),
        None => None,
    };

    let response = match found {
        Some((path, name, uuid)) => {
            record.pack = Some(name);
            record.pack_uuid = Some(uuid);
            ServeFile::new(path).oneshot(req).await.into_response()
        }
        None => StatusCode::NOT_FOUND.into_response(),
    };

    analytics::track(record, response)
}
