use axum::{
    extract::{Path, State},
    http::StatusCode,
    Json,
};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::server::ServerState;
use crate::session::ServerSession;

#[derive(Debug, Serialize)]
pub struct HealthResponse {
    pub status: String,
    pub version: String,
}

#[derive(Debug, Deserialize)]
pub struct CreateSessionRequest {
    pub name: String,
}

#[derive(Debug, Deserialize)]
pub struct ApiTurnRequest {
    pub prompt: String,
}

#[derive(Debug, Serialize)]
pub struct SessionResponse {
    pub id: Uuid,
    pub name: String,
    pub message_count: usize,
}

#[derive(Debug, Serialize)]
pub struct ApiTurnResponse {
    pub response: String,
}

pub async fn health() -> Json<HealthResponse> {
    Json(HealthResponse {
        status: "ok".to_string(),
        version: env!("CARGO_PKG_VERSION").to_string(),
    })
}

pub async fn list_sessions(state: State<ServerState>) -> Json<Vec<SessionResponse>> {
    let inner = state.read().await;
    let sessions = inner
        .sessions
        .iter()
        .map(|s| SessionResponse {
            id: s.id,
            name: s.session.name.clone(),
            message_count: s.session.message_count,
        })
        .collect();
    Json(sessions)
}

pub async fn create_session(
    state: State<ServerState>,
    Json(req): Json<CreateSessionRequest>,
) -> Result<Json<SessionResponse>, StatusCode> {
    let mut inner = state.write().await;
    let session = ServerSession::new(req.name);
    let response = SessionResponse {
        id: session.id,
        name: session.session.name.clone(),
        message_count: session.session.message_count,
    };
    inner.sessions.push(session);
    Ok(Json(response))
}

pub async fn get_session(
    state: State<ServerState>,
    Path(id): Path<Uuid>,
) -> Result<Json<SessionResponse>, StatusCode> {
    let inner = state.read().await;
    let session = inner
        .sessions
        .iter()
        .find(|s| s.id == id)
        .ok_or(StatusCode::NOT_FOUND)?;

    Ok(Json(SessionResponse {
        id: session.id,
        name: session.session.name.clone(),
        message_count: session.session.message_count,
    }))
}

pub async fn run_turn(
    state: State<ServerState>,
    Path(id): Path<Uuid>,
    Json(req): Json<ApiTurnRequest>,
) -> Result<Json<ApiTurnResponse>, StatusCode> {
    // Validate session exists with read lock
    {
        let inner = state.read().await;
        inner
            .sessions
            .iter()
            .find(|s| s.id == id)
            .ok_or(StatusCode::NOT_FOUND)?;
    }

    // Add user message with write lock
    {
        let mut inner = state.write().await;
        let session = inner
            .sessions
            .iter_mut()
            .find(|s| s.id == id)
            .ok_or(StatusCode::NOT_FOUND)?;
        session.add_message("user".to_string(), req.prompt.clone());
    }

    // Clone the runtime Arc out of the state so we can release the lock
    // before the potentially long-running LLM call.  Without this, the
    // read lock on ServerInner is held for the entire duration of the turn,
    // blocking every write operation (e.g. create_session) on the server.
    let runtime = {
        let inner = state.read().await;
        inner.runtime.clone()
    };

    // Execute turn without holding any ServerInner lock
    let response = runtime
        .run_turn(&req.prompt)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    // Store assistant response with write lock
    {
        let mut inner = state.write().await;
        let session = inner
            .sessions
            .iter_mut()
            .find(|s| s.id == id)
            .ok_or(StatusCode::INTERNAL_SERVER_ERROR)?;
        session.add_message("assistant".to_string(), response.clone());
    }

    Ok(Json(ApiTurnResponse { response }))
}
