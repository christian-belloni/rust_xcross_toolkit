//! Server-rendered dashboards (login, user, team, super admin).

use std::sync::OnceLock;

use axum::extract::{Form, Path, State};
use axum::http::{header, HeaderMap};
use axum::response::{Html, IntoResponse, Redirect, Response};
use axum::routing::{get, post};
use axum::Router;
use minijinja::value::Serde;
use serde::Deserialize;
use serde_json::json;

use crate::api::{self, ApiError, AppState, CurrentUser};
use crate::auth;
use crate::db::User;

/// Like [`CurrentUser`], but sends the browser to the login page instead of
/// returning 401.
pub struct WebUser(pub User);

impl axum::extract::FromRequestParts<AppState> for WebUser {
    type Rejection = Redirect;

    async fn from_request_parts(
        parts: &mut axum::http::request::Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        CurrentUser::from_request_parts(parts, state)
            .await
            .map(|CurrentUser(user)| WebUser(user))
            .map_err(|_| Redirect::to("/login"))
    }
}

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
<p>{{ email }} ({{ role }}) - <a href="/logout">Sign out</a>{% if is_admin %} - <a href="/admin">Administration</a>{% endif %}</p>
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
<p>Your role: {{ role }}</p>
{% if can_admin %}
<h2>Invite a member</h2>
<form method="post" action="/teams/{{ team }}/members">
  <p><label>Email <input name="email" type="email" required></label>
     <select name="role"><option>member</option><option>admin</option></select>
     <button type="submit">Add</button></p>
</form>
{% endif %}
<h2>Members</h2>
<table>
<tr><th>Email</th><th>Role</th><th>Fingerprint</th><th>Team key</th><th></th></tr>
{%- for member in members %}
<tr>
  <td>{{ member.email }}</td><td>{{ member.role }}</td>
  <td><code>{{ member.fingerprint or "not uploaded" }}</code></td>
  <td>{{ "granted" if member.has_key else "missing" }}</td>
  <td>{% if can_admin and member.email != email %}<form method="post" action="/teams/{{ team }}/members/{{ member.email }}/remove"><button type="submit">Remove</button></form>{% endif %}</td>
</tr>
{%- endfor %}
</table>
<h2>Secrets</h2>
{%- for store in stores %}
<h3>{{ store.name }}</h3>
<ul>
{%- for secret in store.secrets %}
  <li>{{ secret.name }} ({{ secret.kind }}, v{{ secret.version }})</li>
{%- endfor %}
</ul>
{%- endfor %}
<h2>Activity</h2>
<ul>
{%- for entry in audit %}
  <li>{{ entry.actor }} {{ entry.action }} {{ entry.object }}</li>
{%- endfor %}
</ul>
</body></html>"#;

const ADMIN: &str = r#"<!doctype html>
<html><head><title>Administration</title></head>
<body>
<p><a href="/">Back</a></p>
<h1>Administration</h1>
<h2>Users</h2>
<table>
<tr><th>Email</th><th>Role</th><th></th></tr>
{%- for user in users %}
<tr>
  <td>{{ user.email }}</td><td>{{ user.role }}</td>
  <td><form method="post" action="/admin/users/{{ user.email }}/role">
    <select name="role"><option>user</option><option>super_admin</option></select>
    <button type="submit">Set</button></form></td>
</tr>
{%- endfor %}
</table>
<h2>Teams</h2>
<ul>
{%- for team in teams %}
  <li><a href="/teams/{{ team.name }}">{{ team.name }}</a></li>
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
        env.add_template("admin", ADMIN).expect("valid template");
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

fn set_cookie(state: &AppState, value: &str) -> String {
    let secure = if state.config.base_url.starts_with("https://") {
        "; Secure"
    } else {
        ""
    };
    format!("{value}; HttpOnly; SameSite=Strict; Path=/{secure}")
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
    let user = api::authenticate(&state, &form.email, &form.password)?;
    let token = auth::new_token();
    state.database.create_token(user.id, &auth::token_hash(&token))?;
    let cookie = set_cookie(&state, &format!("session={token}"));
    Ok(([(header::SET_COOKIE, cookie)], Redirect::to("/")).into_response())
}

async fn logout(State(state): State<AppState>, headers: HeaderMap) -> Response {
    if let Some(token) = api::cookies(&headers).remove("session") {
        let _ = state.database.delete_token(&auth::token_hash(&token));
    }
    (
        [(header::SET_COOKIE, set_cookie(&state, "session=; Max-Age=0"))],
        Redirect::to("/login"),
    )
        .into_response()
}

async fn dashboard(
    State(state): State<AppState>,
    WebUser(user): WebUser,
) -> Result<Html<String>, ApiError> {
    let teams: Vec<serde_json::Value> = state
        .database
        .teams_for_user(user.id)?
        .into_iter()
        .map(|(_, name, role)| json!({ "name": name, "role": role }))
        .collect();
    page(
        "dashboard",
        minijinja::context! {
            email => user.email.clone(),
            role => user.role.clone(),
            is_admin => user.role == "super_admin",
            teams => Serde(teams),
        },
    )
}

async fn team_page(
    State(state): State<AppState>,
    WebUser(user): WebUser,
    Path(name): Path<String>,
) -> Result<Html<String>, ApiError> {
    let team = state
        .database
        .team_id_by_name(&name)?
        .ok_or_else(ApiError::not_found)?;
    let role = state
        .database
        .member_role(team, user.id)?
        .ok_or_else(ApiError::forbidden)?;

    let members: Vec<serde_json::Value> = state
        .database
        .members(team)?
        .into_iter()
        .map(|member| {
            json!({
                "email": member.email,
                "role": member.role,
                "fingerprint": member.fingerprint,
                "has_key": state.database
                    .wrapped_key(&format!("team:{team}"), member.id, "team")
                    .unwrap_or(None)
                    .is_some(),
            })
        })
        .collect();

    // Secrets grouped by store.
    let mut by_store: std::collections::BTreeMap<String, Vec<serde_json::Value>> =
        std::collections::BTreeMap::new();
    for secret in state.database.secrets(&format!("team:{team}"))? {
        by_store.entry(secret.store.clone()).or_default().push(json!({
            "name": secret.name,
            "kind": secret.kind,
            "version": secret.version,
        }));
    }
    let stores: Vec<serde_json::Value> = by_store
        .into_iter()
        .map(|(name, secrets)| json!({ "name": name, "secrets": secrets }))
        .collect();

    let audit: Vec<serde_json::Value> = state
        .database
        .audit_entries(200)?
        .into_iter()
        .filter(|entry| entry.object.starts_with(&format!("team:{team}")))
        .map(|entry| {
            json!({
                "actor": entry.actor,
                "action": entry.action,
                "object": entry.object,
            })
        })
        .collect();

    page(
        "team",
        minijinja::context! {
            team => name,
            email => user.email,
            role => role.clone(),
            can_admin => role == "admin",
            members => Serde(members),
            stores => Serde(stores),
            audit => Serde(audit),
        },
    )
}

#[derive(Deserialize)]
struct MemberForm {
    email: String,
    role: String,
}

async fn add_member(
    State(state): State<AppState>,
    WebUser(user): WebUser,
    Path(name): Path<String>,
    Form(form): Form<MemberForm>,
) -> Result<Redirect, ApiError> {
    let team = state
        .database
        .team_id_by_name(&name)?
        .ok_or_else(ApiError::not_found)?;
    if state.database.member_role(team, user.id)?.as_deref() != Some("admin") {
        return Err(ApiError::forbidden());
    }
    if !matches!(form.role.as_str(), "admin" | "member") {
        return Err(ApiError::bad_request("role must be admin or member"));
    }
    let member = state
        .database
        .user_by_email(&form.email)?
        .ok_or_else(|| ApiError::bad_request("no such user"))?;
    state.database.add_member(team, member.id, &form.role)?;
    state
        .database
        .audit(&user.email, "add-member", &format!("team:{team}/{}", form.email))?;
    Ok(Redirect::to(&format!("/teams/{name}")))
}

async fn remove_member(
    State(state): State<AppState>,
    WebUser(user): WebUser,
    Path((name, email)): Path<(String, String)>,
) -> Result<Redirect, ApiError> {
    let team = state
        .database
        .team_id_by_name(&name)?
        .ok_or_else(ApiError::not_found)?;
    if state.database.member_role(team, user.id)?.as_deref() != Some("admin") {
        return Err(ApiError::forbidden());
    }
    let member = state
        .database
        .user_by_email(&email)?
        .ok_or_else(ApiError::not_found)?;
    if member.id == user.id {
        return Err(ApiError::bad_request("admins cannot remove themselves"));
    }
    state.database.remove_member(team, member.id)?;
    // The team key should be rotated after a removal (secretctl team rotate);
    // the audit entry records it.
    state
        .database
        .audit(&user.email, "remove-member", &format!("team:{team}/{email}"))?;
    Ok(Redirect::to(&format!("/teams/{name}")))
}

async fn admin_page(
    State(state): State<AppState>,
    WebUser(user): WebUser,
) -> Result<Html<String>, ApiError> {
    if user.role != "super_admin" {
        return Err(ApiError::forbidden());
    }
    let users: Vec<serde_json::Value> = state
        .database
        .users()?
        .into_iter()
        .map(|user| json!({ "email": user.email, "role": user.role }))
        .collect();
    let teams: Vec<serde_json::Value> = state
        .database
        .teams()?
        .into_iter()
        .map(|(_, name)| json!({ "name": name }))
        .collect();
    page(
        "admin",
        minijinja::context! { users => Serde(users), teams => Serde(teams) },
    )
}

#[derive(Deserialize)]
struct RoleForm {
    role: String,
}

async fn admin_set_role(
    State(state): State<AppState>,
    WebUser(user): WebUser,
    Path(email): Path<String>,
    Form(form): Form<RoleForm>,
) -> Result<Redirect, ApiError> {
    if user.role != "super_admin" {
        return Err(ApiError::forbidden());
    }
    if !matches!(form.role.as_str(), "user" | "super_admin") {
        return Err(ApiError::bad_request("role must be user or super_admin"));
    }
    let target = state
        .database
        .user_by_email(&email)?
        .ok_or_else(ApiError::not_found)?;
    state.database.set_user_role(target.id, &form.role)?;
    state
        .database
        .audit(&user.email, "set-role", &format!("user:{email}"))?;
    Ok(Redirect::to("/admin"))
}

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/", get(dashboard))
        .route("/login", get(login_page).post(login_form))
        .route("/logout", get(logout))
        .route("/teams/{team}", get(team_page))
        .route("/teams/{team}/members", post(add_member))
        .route("/teams/{team}/members/{email}/remove", post(remove_member))
        .route("/admin", get(admin_page))
        .route("/admin/users/{email}/role", post(admin_set_role))
}
