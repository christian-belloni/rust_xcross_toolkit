//! JSON API (v1) and authentication extractor.

use std::collections::HashMap;

use axum::extract::{Path, State};
use axum::http::{header, HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{delete, get, post, put};
use axum::{Json, Router};
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use serde::Deserialize;
use serde_json::{json, Value};

use crate::auth;
use crate::db::{Database, User};
use crate::storage::BlobStore;

#[derive(Clone)]
pub struct AppState {
    pub database: Database,
    pub storage: BlobStore,
}

/// An API error rendered as `{"error": "..."}`.
pub struct ApiError {
    status: StatusCode,
    message: String,
}

impl ApiError {
    pub fn new(status: StatusCode, message: impl Into<String>) -> Self {
        Self {
            status,
            message: message.into(),
        }
    }

    pub fn bad_request(message: impl Into<String>) -> Self {
        Self::new(StatusCode::BAD_REQUEST, message)
    }

    pub fn unauthorized() -> Self {
        Self::new(StatusCode::UNAUTHORIZED, "authentication required")
    }

    pub fn forbidden() -> Self {
        Self::new(StatusCode::FORBIDDEN, "permission denied")
    }

    pub fn not_found() -> Self {
        Self::new(StatusCode::NOT_FOUND, "not found")
    }

    pub fn internal(message: impl Into<String>) -> Self {
        Self::new(StatusCode::INTERNAL_SERVER_ERROR, message)
    }
}

impl From<String> for ApiError {
    fn from(message: String) -> Self {
        Self::internal(message)
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        (self.status, Json(json!({ "error": self.message }))).into_response()
    }
}

pub(crate) fn cookies(headers: &HeaderMap) -> HashMap<String, String> {
    headers
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .flat_map(|value| value.split(';'))
        .filter_map(|pair| pair.trim().split_once('='))
        .map(|(name, value)| (name.to_string(), value.to_string()))
        .collect()
}

fn request_token(headers: &HeaderMap) -> Option<String> {
    if let Some(value) = headers.get(header::AUTHORIZATION).and_then(|v| v.to_str().ok())
        && let Some(token) = value.strip_prefix("Bearer ")
    {
        return Some(token.to_string());
    }
    cookies(headers).remove("session")
}

/// The authenticated user of a request (bearer token or session cookie).
pub struct CurrentUser(pub User);

impl axum::extract::FromRequestParts<AppState> for CurrentUser {
    type Rejection = ApiError;

    async fn from_request_parts(
        parts: &mut axum::http::request::Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let token = request_token(&parts.headers).ok_or_else(ApiError::unauthorized)?;
        let hash = auth::token_hash(&token);
        let user = state
            .database
            .user_by_token_hash(&hash)?
            .ok_or_else(ApiError::unauthorized)?;
        state.database.touch_token(&hash)?;
        Ok(CurrentUser(user))
    }
}

fn team_id(state: &AppState, name: &str) -> Result<u64, ApiError> {
    state
        .database
        .team_id_by_name(name)?
        .ok_or_else(ApiError::not_found)
}

fn member_role(state: &AppState, team: u64, user: &User) -> Result<String, ApiError> {
    state
        .database
        .member_role(team, user.id)?
        .ok_or_else(ApiError::forbidden)
}

fn require_admin(state: &AppState, team: u64, user: &User) -> Result<(), ApiError> {
    if member_role(state, team, user)? == "admin" {
        Ok(())
    } else {
        Err(ApiError::forbidden())
    }
}

fn user_id(state: &AppState, email: &str) -> Result<u64, ApiError> {
    Ok(state
        .database
        .user_by_email(email)?
        .ok_or_else(ApiError::not_found)?
        .id)
}

// -- handlers ---------------------------------------------------------------

#[derive(Deserialize)]
struct LoginRequest {
    email: String,
    password: String,
}

async fn login(
    State(state): State<AppState>,
    Json(request): Json<LoginRequest>,
) -> Result<Json<Value>, ApiError> {
    let user = state
        .database
        .user_by_email(&request.email)?
        .ok_or_else(ApiError::unauthorized)?;
    if !auth::verify_password(&user.password_hash, &request.password) {
        return Err(ApiError::unauthorized());
    }
    let token = auth::new_token();
    state.database.create_token(user.id, &auth::token_hash(&token))?;
    Ok(Json(json!({ "token": token })))
}

async fn me(State(state): State<AppState>, CurrentUser(user): CurrentUser) -> Result<Json<Value>, ApiError> {
    let teams: Vec<Value> = state
        .database
        .teams_for_user(user.id)?
        .into_iter()
        .map(|(id, name, role)| json!({ "id": id, "name": name, "role": role }))
        .collect();
    Ok(Json(json!({
        "email": user.email,
        "role": user.role,
        "teams": teams,
    })))
}

#[derive(Deserialize)]
struct IdentityRequest {
    public_key: String,
    fingerprint: String,
}

async fn put_identity(
    State(state): State<AppState>,
    CurrentUser(user): CurrentUser,
    Json(request): Json<IdentityRequest>,
) -> Result<Json<Value>, ApiError> {
    let public_key = STANDARD
        .decode(&request.public_key)
        .map_err(|_| ApiError::bad_request("public_key is not base64"))?;
    state
        .database
        .set_identity(user.id, &public_key, &request.fingerprint)?;
    Ok(Json(json!({ "fingerprint": request.fingerprint })))
}

async fn get_identity(
    State(state): State<AppState>,
    CurrentUser(user): CurrentUser,
) -> Result<Json<Value>, ApiError> {
    let identity = state.database.identity(user.id)?;
    Ok(Json(match identity {
        Some((public_key, fingerprint)) => json!({
            "public_key": STANDARD.encode(public_key),
            "fingerprint": fingerprint,
        }),
        None => Value::Null,
    }))
}

async fn teams(State(state): State<AppState>, CurrentUser(user): CurrentUser) -> Result<Json<Value>, ApiError> {
    let teams: Vec<Value> = state
        .database
        .teams_for_user(user.id)?
        .into_iter()
        .map(|(id, name, role)| json!({ "id": id, "name": name, "role": role }))
        .collect();
    Ok(Json(Value::Array(teams)))
}

#[derive(Deserialize)]
struct CreateTeamRequest {
    name: String,
}

async fn create_team(
    State(state): State<AppState>,
    CurrentUser(user): CurrentUser,
    Json(request): Json<CreateTeamRequest>,
) -> Result<Json<Value>, ApiError> {
    let id = state.database.create_team(&request.name, user.id)?;
    Ok(Json(json!({ "id": id, "name": request.name })))
}

async fn members(
    State(state): State<AppState>,
    CurrentUser(user): CurrentUser,
    Path(team): Path<String>,
) -> Result<Json<Value>, ApiError> {
    let team = team_id(&state, &team)?;
    member_role(&state, team, &user)?;
    let members: Vec<Value> = state
        .database
        .members(team)?
        .into_iter()
        .map(|member| {
            json!({
                "email": member.email,
                "role": member.role,
                "fingerprint": member.fingerprint,
            })
        })
        .collect();
    Ok(Json(Value::Array(members)))
}

#[derive(Deserialize)]
struct AddMemberRequest {
    email: String,
    #[serde(default = "default_member_role")]
    role: String,
}

fn default_member_role() -> String {
    "member".to_string()
}

async fn add_member(
    State(state): State<AppState>,
    CurrentUser(user): CurrentUser,
    Path(team): Path<String>,
    Json(request): Json<AddMemberRequest>,
) -> Result<Json<Value>, ApiError> {
    let team = team_id(&state, &team)?;
    require_admin(&state, team, &user)?;
    if !matches!(request.role.as_str(), "admin" | "member") {
        return Err(ApiError::bad_request("role must be admin or member"));
    }
    let member = user_id(&state, &request.email)?;
    state.database.add_member(team, member, &request.role)?;
    Ok(Json(json!({ "email": request.email, "role": request.role })))
}

async fn remove_member(
    State(state): State<AppState>,
    CurrentUser(user): CurrentUser,
    Path((team, email)): Path<(String, String)>,
) -> Result<Json<Value>, ApiError> {
    let team = team_id(&state, &team)?;
    require_admin(&state, team, &user)?;
    let member = user_id(&state, &email)?;
    if member == user.id {
        return Err(ApiError::bad_request("admins cannot remove themselves"));
    }
    state.database.remove_member(team, member)?;
    Ok(Json(json!({ "removed": email })))
}

async fn team_key(
    State(state): State<AppState>,
    CurrentUser(user): CurrentUser,
    Path(team): Path<String>,
) -> Result<Json<Value>, ApiError> {
    let team = team_id(&state, &team)?;
    member_role(&state, team, &user)?;
    let key = state
        .database
        .wrapped_key(&format!("team:{team}"), user.id, "team")?;
    Ok(Json(match key {
        Some(key) => json!({ "ciphertext": STANDARD.encode(key) }),
        None => Value::Null,
    }))
}

#[derive(Deserialize)]
struct WrappedKeyRequest {
    ciphertext: String,
}

async fn put_team_key(
    State(state): State<AppState>,
    CurrentUser(user): CurrentUser,
    Path((team, email)): Path<(String, String)>,
    Json(request): Json<WrappedKeyRequest>,
) -> Result<Json<Value>, ApiError> {
    let team = team_id(&state, &team)?;
    require_admin(&state, team, &user)?;
    let member = user_id(&state, &email)?;
    if state.database.member_role(team, member)?.is_none() {
        return Err(ApiError::bad_request("the user is not a team member"));
    }
    let ciphertext = STANDARD
        .decode(&request.ciphertext)
        .map_err(|_| ApiError::bad_request("ciphertext is not base64"))?;
    state
        .database
        .put_wrapped_key(&format!("team:{team}"), member, "team", &ciphertext)?;
    Ok(Json(json!({ "wrapped_for": email })))
}

#[derive(Deserialize)]
struct PutSecretRequest {
    ciphertext: String,
    #[serde(default = "default_store")]
    store: String,
    #[serde(default = "default_kind")]
    kind: String,
    #[serde(default = "default_content_type")]
    content_type: String,
}

fn default_store() -> String {
    "generic".to_string()
}

fn default_kind() -> String {
    "generic".to_string()
}

fn default_content_type() -> String {
    "application/octet-stream".to_string()
}

fn put_secret(
    state: &AppState,
    owner: &str,
    name: &str,
    request: PutSecretRequest,
) -> Result<Value, ApiError> {
    let ciphertext = STANDARD
        .decode(&request.ciphertext)
        .map_err(|_| ApiError::bad_request("ciphertext is not base64"))?;
    let blob_key = format!("secrets/{owner}/{name}/{}", auth::new_token());
    state.storage.put(&blob_key, &ciphertext)?;
    let previous = state.database.secret(owner, name)?;
    let version = state
        .database
        .put_secret(owner, name, &request.store, &request.kind, &request.content_type, &blob_key)?;
    if let Some(previous) = previous {
        state.storage.delete(&previous.blob_key)?;
    }
    Ok(json!({ "name": name, "version": version }))
}

fn get_secret(state: &AppState, owner: &str, name: &str) -> Result<Value, ApiError> {
    let secret = state
        .database
        .secret(owner, name)?
        .ok_or_else(ApiError::not_found)?;
    let ciphertext = state
        .storage
        .get(&secret.blob_key)?
        .ok_or_else(|| ApiError::internal("the secret data is missing"))?;
    Ok(json!({
        "name": secret.name,
        "store": secret.store,
        "kind": secret.kind,
        "version": secret.version,
        "content_type": secret.content_type,
        "updated_at": secret.updated_at,
        "ciphertext": STANDARD.encode(ciphertext),
    }))
}

fn list_secrets(state: &AppState, owner: &str) -> Result<Value, ApiError> {
    let secrets: Vec<Value> = state
        .database
        .secrets(owner)?
        .into_iter()
        .map(|secret| {
            json!({
                "name": secret.name,
                "store": secret.store,
                "kind": secret.kind,
                "version": secret.version,
                "content_type": secret.content_type,
                "updated_at": secret.updated_at,
            })
        })
        .collect();
    Ok(Value::Array(secrets))
}

async fn list_team_secrets(
    State(state): State<AppState>,
    CurrentUser(user): CurrentUser,
    Path(team): Path<String>,
) -> Result<Json<Value>, ApiError> {
    let team = team_id(&state, &team)?;
    member_role(&state, team, &user)?;
    Ok(Json(list_secrets(&state, &format!("team:{team}"))?))
}

async fn get_team_secret(
    State(state): State<AppState>,
    CurrentUser(user): CurrentUser,
    Path((team, name)): Path<(String, String)>,
) -> Result<Json<Value>, ApiError> {
    let team = team_id(&state, &team)?;
    member_role(&state, team, &user)?;
    Ok(Json(get_secret(&state, &format!("team:{team}"), &name)?))
}

async fn put_team_secret(
    State(state): State<AppState>,
    CurrentUser(user): CurrentUser,
    Path((team, name)): Path<(String, String)>,
    Json(request): Json<PutSecretRequest>,
) -> Result<Json<Value>, ApiError> {
    let team = team_id(&state, &team)?;
    member_role(&state, team, &user)?;
    Ok(Json(put_secret(&state, &format!("team:{team}"), &name, request)?))
}

async fn list_user_secrets(
    State(state): State<AppState>,
    CurrentUser(user): CurrentUser,
) -> Result<Json<Value>, ApiError> {
    Ok(Json(list_secrets(&state, &format!("user:{}", user.id))?))
}

async fn get_user_secret(
    State(state): State<AppState>,
    CurrentUser(user): CurrentUser,
    Path(name): Path<String>,
) -> Result<Json<Value>, ApiError> {
    Ok(Json(get_secret(&state, &format!("user:{}", user.id), &name)?))
}

async fn put_user_secret(
    State(state): State<AppState>,
    CurrentUser(user): CurrentUser,
    Path(name): Path<String>,
    Json(request): Json<PutSecretRequest>,
) -> Result<Json<Value>, ApiError> {
    Ok(Json(put_secret(&state, &format!("user:{}", user.id), &name, request)?))
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/v1/auth/login", post(login))
        .route("/api/v1/me", get(me))
        .route("/api/v1/keys", get(get_identity).put(put_identity))
        .route("/api/v1/teams", get(teams).post(create_team))
        .route("/api/v1/teams/{team}/members", get(members).post(add_member))
        .route("/api/v1/teams/{team}/members/{email}", delete(remove_member))
        .route("/api/v1/teams/{team}/keys", get(team_key))
        .route("/api/v1/teams/{team}/keys/{email}", put(put_team_key))
        .route("/api/v1/teams/{team}/secrets", get(list_team_secrets))
        .route(
            "/api/v1/teams/{team}/secrets/{name}",
            get(get_team_secret).put(put_team_secret),
        )
        .route("/api/v1/user/secrets", get(list_user_secrets))
        .route(
            "/api/v1/user/secrets/{name}",
            get(get_user_secret).put(put_user_secret),
        )
}
