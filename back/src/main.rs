mod agent;
mod config;
mod findings;
mod graphql;
mod llm;
mod scheduler;
mod telegram;
mod tools;

use agent::{AuditReport, ScanStats, ScanUpdate};
use async_graphql_axum::{GraphQLRequest, GraphQLResponse};
use axum::{
    extract::{Request, State},
    http::{header, HeaderValue, Method},
    middleware::{self, Next},
    response::{Json, Response},
    routing::{get, post},
    Router,
};
use config::{AppConfig, SharedConfig};
use graphql::types::{ScanStateGql, ScanUpdateGql};
use std::sync::Arc;
use tokio::sync::{broadcast, RwLock};
use tower_http::cors::CorsLayer;
use tower_http::services::ServeDir;
use tracing::info;

#[derive(Clone)]
pub struct AppState {
    pub config: SharedConfig,
    pub scan_state: Arc<RwLock<ScanState>>,
    pub last_report: Arc<RwLock<Option<AuditReport>>>,
    pub scan_updates: Arc<RwLock<Vec<ScanUpdateGql>>>,
    pub update_tx: broadcast::Sender<ScanUpdate>,
    pub schema: graphql::SentinelSchema,
}

pub struct ScanState {
    pub state: ScanStateGql,
    pub scan_id: Option<String>,
    pub current_phase: Option<String>,
    pub phase_progress: Vec<String>,
    pub findings: Vec<findings::Finding>,
    pub stats: ScanStats,
    pub error: Option<String>,
}

impl Default for ScanState {
    fn default() -> Self {
        Self {
            state: ScanStateGql::Idle,
            scan_id: None,
            current_phase: None,
            phase_progress: vec![],
            findings: vec![],
            stats: ScanStats::default(),
            error: None,
        }
    }
}

async fn graphql_handler(State(state): State<AppState>, req: GraphQLRequest) -> GraphQLResponse {
    state.schema.execute(req.into_inner()).await.into()
}

async fn no_cache(req: Request, next: Next) -> Response {
    let mut response = next.run(req).await;
    response.headers_mut().insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("no-cache, no-store, must-revalidate"),
    );
    response
}

async fn poll_updates(State(state): State<AppState>) -> Json<serde_json::Value> {
    let scan = state.scan_state.read().await;
    let updates = state.scan_updates.read().await;

    Json(serde_json::json!({
        "state": format!("{:?}", scan.state),
        "scanId": scan.scan_id,
        "currentPhase": scan.current_phase,
        "phaseProgress": scan.phase_progress,
        "findingsCount": scan.findings.len(),
        "stats": {
            "critical": scan.stats.critical,
            "high": scan.stats.high,
            "medium": scan.stats.medium,
            "low": scan.stats.low,
            "info": scan.stats.info,
        },
        "updatesCount": updates.len(),
        "error": scan.error,
    }))
}

async fn get_updates(State(state): State<AppState>) -> Json<Vec<serde_json::Value>> {
    let updates = state.scan_updates.read().await;
    let result: Vec<serde_json::Value> = updates
        .iter()
        .map(|u| {
            serde_json::json!({
                "type": u.update_type,
                "phase": u.phase,
                "logMessage": u.log_message,
                "finding": u.finding.as_ref().map(|f| serde_json::json!({
                    "id": f.id.to_string(),
                    "severity": f.severity,
                    "title": f.title,
                    "category": f.category,
                })),
                "stats": u.stats.as_ref().map(|s| serde_json::json!({
                    "critical": s.critical,
                    "high": s.high,
                    "medium": s.medium,
                    "low": s.low,
                })),
            })
        })
        .collect();
    Json(result)
}

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt::init();

    let config = AppConfig::load();
    match config.active_channel() {
        Some(ch) => info!(
            "Config loaded: {} channel(s), active=\"{}\" ({:?} / {})",
            config.channels.len(),
            ch.name,
            ch.provider,
            ch.model
        ),
        None => info!(
            "Config loaded: {} channel(s), no active channel",
            config.channels.len()
        ),
    }

    let shared_config: SharedConfig = Arc::new(RwLock::new(config));
    let (update_tx, _) = broadcast::channel::<ScanUpdate>(256);

    // Build state without schema first (we need state for schema)
    let pre_state = AppState {
        config: shared_config.clone(),
        scan_state: Arc::new(RwLock::new(ScanState::default())),
        last_report: Arc::new(RwLock::new(None)),
        scan_updates: Arc::new(RwLock::new(vec![])),
        update_tx: update_tx.clone(),
        schema: graphql::build_schema_placeholder(),
    };

    // Build schema with state
    let schema = graphql::build_schema(pre_state.clone());
    let state = AppState {
        schema,
        ..pre_state
    };

    // Start scheduler
    let sched_config = shared_config.clone();
    let sched_tx = update_tx.clone();
    tokio::spawn(async move {
        scheduler::run_scheduler(sched_config, sched_tx).await;
    });

    let cors = CorsLayer::new()
        .allow_origin(tower_http::cors::Any)
        .allow_methods([Method::GET, Method::POST, Method::OPTIONS])
        .allow_headers(tower_http::cors::Any);

    let app = Router::new()
        .route("/graphql", post(graphql_handler))
        .route("/api/poll", get(poll_updates))
        .route("/api/updates", get(get_updates))
        .with_state(state)
        .fallback_service(ServeDir::new("../front"))
        .layer(middleware::from_fn(no_cache))
        .layer(cors);

    let addr = "0.0.0.0:3000";
    info!("Sentinel running at http://127.0.0.1:3000");

    let listener = tokio::net::TcpListener::bind(addr).await.unwrap();
    axum::serve(listener, app).await.unwrap();
}
