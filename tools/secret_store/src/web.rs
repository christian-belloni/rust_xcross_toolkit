//! Server-rendered dashboards (login, user, team).

use std::sync::OnceLock;

use axum::extract::{Form, Path, State};
use axum::http::header;
use axum::response::{Html, IntoResponse, Redirect, Response};
use axum::routing::{get, post};
use axum::Router;
use minijinja::value::Serde;
use serde::Deserialize;
use serde_json::json;

use crate::api::{self, ApiError, AppState, CurrentUser};
use crate::auth;

const LOGIN: &str = r#"<!doctype html>
<html><head><title>Secret store</title></head>
<body>
<h1>Secret store</h1>
<form method="post" action="/login">
  <p><label>Email <input name="email" type="email" required></label></p>
  <p><label>Password <input name="password" type="password" required></label></p>
  <p><button type="submit">Sign in</button></p>
</form>
</body></html>"#;

const DASHBOARD: &str = r#"<!doctype html>
<html><head><title>Secret store</title></head>
<body>
<p>{{ email }} - <a href="/logout">Sign out</a></p>
<h1>Teams</h1>
<ul>
{%- for team in teams %}
  <li><a href="/teams/{{ team.name }}">{{ team.name }}</a> ({{ team.role }})</li>
{%- endfor %}
</ul>
</body></html>"#;

const TEAM: &str = r#"<!doctype html>
<html><head><title>{{ team }}</title></head>
<body>
<p><a href="/">Back</a></p>
<h1>{{ team }}</h1>
<h2>Secrets</h2>
<ul>
{%- for secret in secrets %}
  <li>{{ secret.name }} ({{ secret.store }}, v{{ secret.version }})</li>
{%- endfor %}
</ul>
<h2>Members</h2>
<ul>
{%- for member in members %}
  <li>{{ member.email }} ({{ member.role }}){% if member.fingerprint %} - {{ member.fingerprint }}{% endif %}</li>
{%- endfor %}
</ul>
</body></html>"#;

fn environment() -> &'static minijinja::Environment<'static> {
    static ENV: OnceLock<minijinja::Environment<'static>> = OnceLock::new();
    ENV.get_or_init(|| {
        let mut env = minijinja::Environment::new();
        env.add_template("login", LOGIN).expect("valid template");
        env.add_template("dashboard", DASHBOARD).expect("valid template");
        env.add_template("team", TEAM).expect("valid template");
        env
    })
}

fn page(template: &str, context: minijinja::Value) -> Result<Html<String>, ApiError> {
    let rendered = environment()
        .get_template(template)
        .and_then(|template| template.render(context))
        .map_err(|e| ApiError::internal(e.to_string()))?;
    Ok(Html(rendered))
}

async fn login_page() -> Result<Html<String>, ApiError> {
    page("login", minijinja::context! {})
}

#[derive(Deserialize)]
struct LoginForm {
    email: String,
    password: String,
}

async fn login_form(
    State(state): State<AppState>,
    Form(form): Form<LoginForm>,
) -> Result<Response, ApiError> {
    let user = state
        .database
        .user_by_email(&form.email)?
        .ok_or_else(ApiError::unauthorized)?;
    if !auth::verify_password(&user.password_hash, &form.password) {
        return Err(ApiError::unauthorized());
    }
    let token = auth::new_token();
    state.database.create_token(user.id, &auth::token_hash(&token))?;
    let cookie = format!("session={token}; HttpOnly; SameSite=Strict; Path=/");
    Ok(([(header::SET_COOKIE, cookie)], Redirect::to("/")).into_response())
}

async fn logout(State(state): State<AppState>, headers: axum::http::HeaderMap) -> Response {
    // Revoke the session token, then clear the cookie.
    if let Some(token) = api::cookies(&headers).remove("session") {
        let _ = state.database.delete_token(&auth::token_hash(&token));
    }
    (
        [(
            header::SET_COOKIE,
            "session=; HttpOnly; SameSite=Strict; Path=/; Max-Age=0",
        )],
        Redirect::to("/login"),
    )
        .into_response()
}

async fn dashboard(
    State(state): State<AppState>,
    CurrentUser(user): CurrentUser,
) -> Result<Html<String>, ApiError> {
    let teams: Vec<serde_json::Value> = state
        .database
        .teams_for_user(user.id)?
        .into_iter()
        .map(|(_, name, role)| json!({ "name": name, "role": role }))
        .collect();
    page(
        "dashboard",
        minijinja::context! { email => user.email, teams => Serde(teams) },
    )
}

async fn team_page(
    State(state): State<AppState>,
    CurrentUser(user): CurrentUser,
    Path(name): Path<String>,
) -> Result<Html<String>, ApiError> {
    let team = state
        .database
        .team_id_by_name(&name)?
        .ok_or_else(ApiError::not_found)?;
    if state.database.member_role(team, user.id)?.is_none() {
        return Err(ApiError::forbidden());
    }
    let members: Vec<serde_json::Value> = state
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
    let secrets: Vec<serde_json::Value> = state
        .database
        .secrets(&format!("team:{team}"))?
        .into_iter()
        .map(|secret| {
            json!({
                "name": secret.name,
                "store": secret.store,
                "version": secret.version,
            })
        })
        .collect();
    page(
        "team",
        minijinja::context! { team => name, members => Serde(members), secrets => Serde(secrets) },
    )
}

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/", get(dashboard))
        .route("/login", get(login_page).post(login_form))
        .route("/logout", get(logout))
        .route("/teams/{team}", get(team_page))
}
