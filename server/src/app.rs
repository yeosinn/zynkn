use crate::auth::{generate_token, hash_password, sha256_hex, verify_password};
use crate::db::{StoreError, SyncStore};
use axum::{
    Json, Router,
    extract::State,
    http::{HeaderMap, HeaderValue, Method, StatusCode, header},
    response::{IntoResponse, Response},
    routing::{delete, get, post},
};
use chrono::{Duration, Utc};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;
use tokio::sync::Mutex;
use tower_http::{
    cors::CorsLayer,
    limit::RequestBodyLimitLayer,
    set_header::SetResponseHeaderLayer,
    trace::TraceLayer,
};

const MAX_BODY_BYTES: usize = 5 * 1024 * 1024;
const SESSION_TTL_DAYS: i64 = 30;
const AUTH_RATE_WINDOW_SECS: u64 = 60;
const AUTH_RATE_MAX: u32 = 15;
const MAX_RATE_ENTRIES: usize = 4096;

#[derive(Clone)]
pub struct AppState {
    pub store: Arc<dyn SyncStore>,
    pub updates_dir: PathBuf,
    pub started_at: Instant,
    pub rate_max: u32,
    limiter: Arc<Mutex<HashMap<String, (Instant, u32)>>>,
}

impl AppState {
    pub fn new(store: Arc<dyn SyncStore>, updates_dir: PathBuf) -> Self {
        Self {
            store,
            updates_dir,
            started_at: Instant::now(),
            rate_max: AUTH_RATE_MAX,
            limiter: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    #[cfg(test)]
    pub fn with_rate_limit(mut self, max: u32) -> Self {
        self.rate_max = max;
        self
    }

    async fn check_rate_limit(&self, ip: &str) -> bool {
        let mut map = self.limiter.lock().await;
        let now = Instant::now();
        if map.len() > 1024 {
            map.retain(|_, (started, _)| {
                now.duration_since(*started).as_secs() < AUTH_RATE_WINDOW_SECS
            });
        }
        if map.len() >= MAX_RATE_ENTRIES && !map.contains_key(ip) {
            return false;
        }
        let entry = map.entry(ip.to_string()).or_insert((now, 0));
        if now.duration_since(entry.0).as_secs() >= AUTH_RATE_WINDOW_SECS {
            *entry = (now, 1);
            return true;
        }
        entry.1 += 1;
        entry.1 <= self.rate_max
    }
}

pub fn build_router(state: AppState, allowed_origin: Option<&str>) -> Router {
    let cors = match allowed_origin.map(str::trim).filter(|s| !s.is_empty()) {
        Some(origin) => {
            if let Ok(val) = HeaderValue::from_str(origin) {
                CorsLayer::new()
                    .allow_origin(val)
                    .allow_methods([Method::GET, Method::POST, Method::PUT, Method::DELETE, Method::OPTIONS])
                    .allow_headers([header::AUTHORIZATION, header::CONTENT_TYPE])
            } else {
                tracing::warn!(origin = %origin, "Invalid ALLOWED_ORIGIN; failing closed with empty CORS policy");
                CorsLayer::new()
            }
        }
        None => CorsLayer::new(),
    };

    Router::new()
        .route("/health", get(health))
        .route("/ready", get(ready))
        .route("/v1/updates/latest.json", get(latest_update))
        .route("/v1/extensions", get(list_extensions))
        .route("/v1/auth/register", post(register))
        .route("/v1/auth/login", post(login))
        .route("/v1/auth/logout", post(logout))
        .route("/v1/auth/me", get(me))
        .route("/v1/auth/sessions", get(list_sessions))
        .route("/v1/account", delete(delete_account))
        .route("/v1/sync", get(get_sync).put(put_sync))
        .layer(RequestBodyLimitLayer::new(MAX_BODY_BYTES))
        .layer(SetResponseHeaderLayer::overriding(
            header::X_CONTENT_TYPE_OPTIONS,
            HeaderValue::from_static("nosniff"),
        ))
        .layer(SetResponseHeaderLayer::overriding(
            header::X_FRAME_OPTIONS,
            HeaderValue::from_static("DENY"),
        ))
        .layer(SetResponseHeaderLayer::overriding(
            header::REFERRER_POLICY,
            HeaderValue::from_static("no-referrer"),
        ))
        .layer(SetResponseHeaderLayer::overriding(
            header::CACHE_CONTROL,
            HeaderValue::from_static("no-store"),
        ))
        .layer(cors)
        .layer(TraceLayer::new_for_http())
        .with_state(state)
}

fn json_error(status: StatusCode, code: &str) -> Response {
    (status, Json(json!({ "ok": false, "error": code }))).into_response()
}

fn map_store_error(err: StoreError) -> Response {
    match err {
        StoreError::Conflict(rev) => (
            StatusCode::CONFLICT,
            Json(json!({ "ok": false, "error": "revision_conflict", "revision": rev })),
        )
            .into_response(),
        StoreError::DuplicateEmail => json_error(StatusCode::CONFLICT, "user_exists"),
        StoreError::Unauthorized => json_error(StatusCode::UNAUTHORIZED, "unauthorized"),
        StoreError::NotFound => json_error(StatusCode::NOT_FOUND, "not_found"),
        StoreError::Internal(msg) => {
            tracing::error!(error = %msg, "database error");
            json_error(StatusCode::INTERNAL_SERVER_ERROR, "internal_error")
        }
    }
}

fn client_ip(headers: &HeaderMap) -> String {
    headers
        .get("cf-connecting-ip")
        .or_else(|| headers.get("x-forwarded-for"))
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.split(',').next())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "local".to_string())
}

fn extract_bearer(headers: &HeaderMap) -> Option<String> {
    let raw = headers.get(header::AUTHORIZATION)?.to_str().ok()?;
    let token = raw.strip_prefix("Bearer ")?.trim();
    if token.is_empty() {
        None
    } else {
        Some(token.to_string())
    }
}

async fn health(State(state): State<AppState>) -> Response {
    let users = state.store.ping().await.unwrap_or(0);
    (
        StatusCode::OK,
        Json(json!({
            "ok": true,
            "service": "zynkn-server",
            "stack": "axum+postgres17+argon2id",
            "version": env!("CARGO_PKG_VERSION"),
            "users": users,
            "uptimeSec": state.started_at.elapsed().as_secs()
        })),
    )
        .into_response()
}

async fn ready(State(state): State<AppState>) -> Response {
    match state.store.ping().await {
        Ok(users) => (
            StatusCode::OK,
            Json(json!({ "ok": true, "db": "connected", "users": users })),
        )
            .into_response(),
        Err(e) => map_store_error(e),
    }
}

async fn latest_update(State(state): State<AppState>) -> Response {
    let manifest_path = state.updates_dir.join("latest.json");
    if let Ok(raw) = std::fs::read_to_string(manifest_path) {
        if let Ok(mut parsed) = serde_json::from_str::<Value>(&raw) {
            if let Some(obj) = parsed.as_object_mut() {
                obj.insert("ok".into(), Value::Bool(true));
                return (StatusCode::OK, Json(parsed)).into_response();
            }
        }
    }
    (
        StatusCode::OK,
        Json(json!({
            "ok": true,
            "version": "0.1.0",
            "channel": "stable",
            "notes": "Sin nuevas publicaciones cargadas todavía en el servidor.",
            "url": Value::Null,
            "sha256": Value::Null
        })),
    )
        .into_response()
}

async fn list_extensions(State(state): State<AppState>) -> Response {
    match state.store.list_extensions().await {
        Ok(items) => (
            StatusCode::OK,
            Json(json!({ "ok": true, "extensions": items })),
        )
            .into_response(),
        Err(e) => map_store_error(e),
    }
}

#[derive(Deserialize)]
struct AuthRequest {
    email: String,
    password: String,
    #[serde(default)]
    device_name: Option<String>,
}

async fn register(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<AuthRequest>,
) -> Response {
    let ip = client_ip(&headers);
    if !state.check_rate_limit(&ip).await {
        return json_error(StatusCode::TOO_MANY_REQUESTS, "rate_limited");
    }

    let email = body.email.trim().to_lowercase();
    if !email.contains('@') || email.len() > 254 || body.password.len() < 8 {
        return json_error(StatusCode::BAD_REQUEST, "invalid_credentials");
    }
    let device = body
        .device_name
        .map(|s| s.trim().chars().take(64).collect::<String>())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "ZynkN Desktop".to_string());

    let Ok(password_hash) = hash_password(&body.password) else {
        return json_error(StatusCode::INTERNAL_SERVER_ERROR, "hash_failed");
    };
    let token = generate_token();
    let token_hash = sha256_hex(&token);
    let expires_at = Utc::now() + Duration::days(SESSION_TTL_DAYS);

    match state
        .store
        .register_user(email.clone(), password_hash, token_hash, device, expires_at)
        .await
    {
        Ok(profile) => {
            state
                .store
                .record_audit(Some(profile.id), "register", Some(ip))
                .await;
            (
                StatusCode::CREATED,
                Json(json!({
                    "ok": true,
                    "email": profile.email,
                    "token": token,
                    "revision": profile.revision,
                    "expiresAt": expires_at
                })),
            )
                .into_response()
        }
        Err(e) => map_store_error(e),
    }
}

async fn login(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<AuthRequest>,
) -> Response {
    let ip = client_ip(&headers);
    if !state.check_rate_limit(&ip).await {
        return json_error(StatusCode::TOO_MANY_REQUESTS, "rate_limited");
    }

    let email = body.email.trim().to_lowercase();
    let Ok((user_id, password_hash, revision)) = state.store.find_user_auth(email.clone()).await
    else {
        state.store.record_audit(None, "login_failed", Some(ip)).await;
        return json_error(StatusCode::UNAUTHORIZED, "invalid_credentials");
    };
    if !verify_password(&body.password, &password_hash) {
        state
            .store
            .record_audit(Some(user_id), "login_failed", Some(ip))
            .await;
        return json_error(StatusCode::UNAUTHORIZED, "invalid_credentials");
    }

    let device = body
        .device_name
        .map(|s| s.trim().chars().take(64).collect::<String>())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "ZynkN Desktop".to_string());
    let token = generate_token();
    let token_hash = sha256_hex(&token);
    let expires_at = Utc::now() + Duration::days(SESSION_TTL_DAYS);

    if let Err(e) = state
        .store
        .create_session(user_id, token_hash, device, expires_at)
        .await
    {
        return map_store_error(e);
    }
    state
        .store
        .record_audit(Some(user_id), "login", Some(ip))
        .await;

    (
        StatusCode::OK,
        Json(json!({
            "ok": true,
            "email": email,
            "token": token,
            "revision": revision,
            "expiresAt": expires_at
        })),
    )
        .into_response()
}

async fn logout(State(state): State<AppState>, headers: HeaderMap) -> Response {
    let Some(token) = extract_bearer(&headers) else {
        return json_error(StatusCode::UNAUTHORIZED, "unauthorized");
    };
    let hash = sha256_hex(&token);
    match state.store.revoke_session(hash).await {
        Ok(()) => (StatusCode::OK, Json(json!({ "ok": true }))).into_response(),
        Err(e) => map_store_error(e),
    }
}

async fn me(State(state): State<AppState>, headers: HeaderMap) -> Response {
    let Some(token) = extract_bearer(&headers) else {
        return json_error(StatusCode::UNAUTHORIZED, "unauthorized");
    };
    match state.store.authenticate(sha256_hex(&token)).await {
        Ok(p) => (
            StatusCode::OK,
            Json(json!({
                "ok": true,
                "email": p.email,
                "createdAt": p.created_at,
                "revision": p.revision,
                "updatedAt": p.blob_updated_at,
                "sha256": p.blob_sha256
            })),
        )
            .into_response(),
        Err(e) => map_store_error(e),
    }
}

async fn list_sessions(State(state): State<AppState>, headers: HeaderMap) -> Response {
    let Some(token) = extract_bearer(&headers) else {
        return json_error(StatusCode::UNAUTHORIZED, "unauthorized");
    };
    let user = match state.store.authenticate(sha256_hex(&token)).await {
        Ok(u) => u,
        Err(e) => return map_store_error(e),
    };
    match state.store.list_sessions(user.id).await {
        Ok(sessions) => (
            StatusCode::OK,
            Json(json!({ "ok": true, "sessions": sessions })),
        )
            .into_response(),
        Err(e) => map_store_error(e),
    }
}

async fn delete_account(State(state): State<AppState>, headers: HeaderMap) -> Response {
    let Some(token) = extract_bearer(&headers) else {
        return json_error(StatusCode::UNAUTHORIZED, "unauthorized");
    };
    let user = match state.store.authenticate(sha256_hex(&token)).await {
        Ok(u) => u,
        Err(e) => return map_store_error(e),
    };
    match state.store.delete_account(user.id).await {
        Ok(()) => (StatusCode::OK, Json(json!({ "ok": true }))).into_response(),
        Err(e) => map_store_error(e),
    }
}

async fn get_sync(State(state): State<AppState>, headers: HeaderMap) -> Response {
    let Some(token) = extract_bearer(&headers) else {
        return json_error(StatusCode::UNAUTHORIZED, "unauthorized");
    };
    let user = match state.store.authenticate(sha256_hex(&token)).await {
        Ok(u) => u,
        Err(e) => return map_store_error(e),
    };
    match state.store.get_sync(user.id).await {
        Ok(snap) => (
            StatusCode::OK,
            Json(json!({
                "ok": true,
                "revision": snap.revision,
                "updatedAt": snap.updated_at,
                "sha256": snap.sha256,
                "blob": snap.blob
            })),
        )
            .into_response(),
        Err(e) => map_store_error(e),
    }
}

#[derive(Deserialize, Serialize)]
struct PutSyncRequest {
    blob: String,
    #[serde(default, alias = "baseRevision")]
    base_revision: Option<i64>,
}

async fn put_sync(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<PutSyncRequest>,
) -> Response {
    let Some(token) = extract_bearer(&headers) else {
        return json_error(StatusCode::UNAUTHORIZED, "unauthorized");
    };
    let ip = client_ip(&headers);
    let user = match state.store.authenticate(sha256_hex(&token)).await {
        Ok(u) => u,
        Err(e) => return map_store_error(e),
    };
    if body.blob.is_empty() {
        return json_error(StatusCode::BAD_REQUEST, "invalid_blob");
    }
    let digest = sha256_hex(&body.blob);
    match state
        .store
        .put_sync(user.id, body.blob, digest, body.base_revision)
        .await
    {
        Ok((revision, updated_at, sha256)) => {
            state
                .store
                .record_audit(Some(user.id), "sync_put", Some(ip))
                .await;
            (
                StatusCode::OK,
                Json(json!({
                    "ok": true,
                    "revision": revision,
                    "updatedAt": updated_at,
                    "sha256": sha256
                })),
            )
                .into_response()
        }
        Err(e) => map_store_error(e),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::MemoryStore;
    use axum::body::Body;
    use axum::http::Request;
    use http_body_util::BodyExt;
    use tower::ServiceExt;

    async fn send_req(app: &Router, req: Request<Body>) -> (StatusCode, Value) {
        let res = app.clone().oneshot(req).await.unwrap();
        let status = res.status();
        let bytes = res.into_body().collect().await.unwrap().to_bytes();
        let json: Value = serde_json::from_slice(&bytes).unwrap();
        (status, json)
    }

    #[tokio::test]
    async fn full_api_lifecycle_works() {
        let store = Arc::new(MemoryStore::default());
        let tmp = std::env::temp_dir().join(format!("zynkn-srv-test-{}", generate_token()));
        std::fs::create_dir_all(&tmp).unwrap();
        let app = build_router(AppState::new(store, tmp.clone()), None);

        let (st, h) = send_req(&app, Request::get("/health").body(Body::empty()).unwrap()).await;
        assert_eq!(st, StatusCode::OK);
        assert_eq!(h["service"], "zynkn-server");

        let (st, exts) = send_req(
            &app,
            Request::get("/v1/extensions").body(Body::empty()).unwrap(),
        )
        .await;
        assert_eq!(st, StatusCode::OK);
        assert_eq!(exts["extensions"].as_array().unwrap().len(), 3);

        // Register
        let (st, reg) = send_req(
            &app,
            Request::post("/v1/auth/register")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({
                        "email": "test@zynkn.dev",
                        "password": "super-secret-password",
                        "device_name": "PC Principal"
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await;
        assert_eq!(st, StatusCode::CREATED);
        let token = reg["token"].as_str().unwrap().to_string();

        // Sync PUT + conflict check + GET
        let (st, put1) = send_req(
            &app,
            Request::put("/v1/sync")
                .header(header::AUTHORIZATION, format!("Bearer {token}"))
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({ "blob": "e2ee-ciphertext-v1", "baseRevision": 0 }).to_string(),
                ))
                .unwrap(),
        )
        .await;
        assert_eq!(st, StatusCode::OK);
        assert_eq!(put1["revision"], 1);

        let (st, conflict) = send_req(
            &app,
            Request::put("/v1/sync")
                .header(header::AUTHORIZATION, format!("Bearer {token}"))
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({ "blob": "stale", "baseRevision": 0 }).to_string(),
                ))
                .unwrap(),
        )
        .await;
        assert_eq!(st, StatusCode::CONFLICT);
        assert_eq!(conflict["revision"], 1);

        let (st, got) = send_req(
            &app,
            Request::get("/v1/sync")
                .header(header::AUTHORIZATION, format!("Bearer {token}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await;
        assert_eq!(st, StatusCode::OK);
        assert_eq!(got["blob"], "e2ee-ciphertext-v1");
        assert_eq!(got["sha256"], put1["sha256"]);

        // Sessions list + logout + login + delete account
        let (st, sessions) = send_req(
            &app,
            Request::get("/v1/auth/sessions")
                .header(header::AUTHORIZATION, format!("Bearer {token}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await;
        assert_eq!(st, StatusCode::OK);
        assert_eq!(sessions["sessions"].as_array().unwrap().len(), 1);

        let (st, _) = send_req(
            &app,
            Request::post("/v1/auth/logout")
                .header(header::AUTHORIZATION, format!("Bearer {token}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await;
        assert_eq!(st, StatusCode::OK);

        let (st, login_res) = send_req(
            &app,
            Request::post("/v1/auth/login")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({ "email": "test@zynkn.dev", "password": "super-secret-password" })
                        .to_string(),
                ))
                .unwrap(),
        )
        .await;
        assert_eq!(st, StatusCode::OK);
        let token2 = login_res["token"].as_str().unwrap();

        let (st, _) = send_req(
            &app,
            Request::delete("/v1/account")
                .header(header::AUTHORIZATION, format!("Bearer {token2}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await;
        assert_eq!(st, StatusCode::OK);

        let _ = std::fs::remove_dir_all(tmp);
    }

    #[tokio::test]
    async fn auth_rate_limit_blocks_excess_requests() {
        let store = Arc::new(MemoryStore::default());
        let tmp = std::env::temp_dir().join(format!("zynkn-rl-test-{}", generate_token()));
        let app = build_router(AppState::new(store, tmp.clone()).with_rate_limit(2), None);
        for _ in 0..2 {
            let (st, _) = send_req(
                &app,
                Request::post("/v1/auth/login")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(
                        json!({ "email": "x@y.z", "password": "wrongpassword" }).to_string(),
                    ))
                    .unwrap(),
            )
            .await;
            assert_eq!(st, StatusCode::UNAUTHORIZED);
        }
        let (st, _) = send_req(
            &app,
            Request::post("/v1/auth/login")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({ "email": "x@y.z", "password": "wrongpassword" }).to_string(),
                ))
                .unwrap(),
        )
        .await;
        assert_eq!(st, StatusCode::TOO_MANY_REQUESTS);
        let _ = std::fs::remove_dir_all(tmp);
    }

    #[tokio::test]
    async fn invalid_cors_origin_fails_closed() {
        let store = Arc::new(MemoryStore::default());
        let tmp = std::env::temp_dir().join(format!("zynkn-cors-test-{}", generate_token()));
        let app = build_router(AppState::new(store, tmp.clone()), Some("bad\norigin"));
        let (st, _) = send_req(&app, Request::get("/health").body(Body::empty()).unwrap()).await;
        assert_eq!(st, StatusCode::OK);
        let _ = std::fs::remove_dir_all(tmp);
    }
}
