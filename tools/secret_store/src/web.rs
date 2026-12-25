//! Server-rendered dashboards (login, user, team, super admin).

use std::sync::OnceLock;

use axum::extract::{Form, Path, Query, State};
use axum::http::{header, HeaderMap, HeaderValue};
use axum::response::{Html, IntoResponse, Redirect, Response};
use axum::routing::{get, post};
use axum::Router;
use minijinja::value::Serde;
use serde::Deserialize;
use serde_json::json;

use crate::api::{self, ApiError, AppState, ClientIp, CurrentUser};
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

const BASE: &str = r#"<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>{% block title %}Secret store{% endblock %}</title>
<link rel="stylesheet" href="/static/pico.css">
<link rel="stylesheet" href="/static/app.css">
</head>
<body>
<div class="app">
<aside class="sidebar">
<a class="brand" href="/">Secret store</a>
<nav>
<ul>
<li><a href="/" {% if active == "teams" %}aria-current="page"{% endif %}>Teams</a></li>
{%- if is_admin %}
<li><a href="/admin" {% if active == "admin" %}aria-current="page"{% endif %}>Administration</a></li>
{%- endif %}
</ul>
</nav>
<footer>
<small>{{ email }}</small>
<a href="/logout">Sign out</a>
</footer>
</aside>
<main class="content">
{% block content %}{% endblock %}
</main>
</div>
</body>
</html>"#;

const LOGIN: &str = r#"<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>Sign in - Secret store</title>
<link rel="stylesheet" href="/static/pico.css">
<link rel="stylesheet" href="/static/app.css">
</head>
<body>
<main class="container">
<article class="login">
<hgroup>
<h1>Secret store</h1>
<p>Sign in to manage team secrets.</p>
</hgroup>
{% if notice %}
<p class="notice {{ notice_kind }}" role="status">{{ notice }}</p>
{% endif %}
<form method="post" action="/login">
<input type="hidden" name="csrf" value="{{ csrf }}">
<label>Email <input name="email" type="email" autocomplete="username" required></label>
<label>Password <input name="password" type="password" autocomplete="current-password" required></label>
<button type="submit">Sign in</button>
</form>
</article>
</main>
</body>
</html>"#;

const DASHBOARD: &str = r#"{% extends "base" %}
{% block title %}Teams - Secret store{% endblock %}
{% block content %}
<header class="page-header">
<hgroup>
<h1>Teams</h1>
<p>{{ email }} ({{ role }})</p>
</hgroup>
</header>
{% if teams %}
<table>
<thead><tr><th>Team</th><th>Your role</th></tr></thead>
<tbody>
{%- for team in teams %}
<tr>
<td><a href="/teams/{{ team.name }}">{{ team.name }}</a></td>
<td><small>{{ team.role }}</small></td>
</tr>
{%- endfor %}
</tbody>
</table>
{% else %}
<p class="empty">You are not a member of any team yet.</p>
{% endif %}
{% endblock %}"#;

const TEAM: &str = r##"{% extends "base" %}
{% block title %}{{ team }} - Secret store{% endblock %}
{% block content %}
<p class="breadcrumb"><a href="/">Teams</a> / {{ team }}</p>
<header class="page-header">
<hgroup>
<h1>{{ team }}</h1>
<p>Your role: {{ role }}</p>
</hgroup>
{% if can_admin %}
<form method="post" action="/teams/{{ team }}/members" class="inline-form">
<input type="hidden" name="csrf" value="{{ csrf }}">
<input name="email" type="email" placeholder="member@example.com" required>
<select name="role"><option>member</option><option>admin</option></select>
<button type="submit">Invite</button>
</form>
{% endif %}
</header>

{% if notice %}
<p class="notice {{ notice_kind }}" role="status">{{ notice }}</p>
{% endif %}

<div class="summary">
<span>{{ summary.members }} members</span>
<span>{{ summary.secrets }} secrets</span>
{% if summary.missing > 0 %}
<span class="label warn">{{ summary.missing }} without team key</span>
{% else %}
<span class="label ok">all keys granted</span>
{% endif %}
</div>

<nav class="subnav">
<a href="#members">Members</a>
<a href="#secrets">Secrets</a>
<a href="#activity">Activity</a>
</nav>

<section id="members">
<h2>Members</h2>
<table>
<thead><tr><th>Email</th><th>Role</th><th>Fingerprint</th><th>Team key</th><th></th></tr></thead>
<tbody>
{%- for member in members %}
<tr>
<td>{{ member.email }}</td>
<td><small>{{ member.role }}</small></td>
<td><code>{{ member.fingerprint or "not uploaded" }}</code></td>
<td>{% if member.has_key %}<span class="label ok">granted</span>{% else %}<span class="label warn">missing</span>{% endif %}</td>
<td class="actions">
{%- if can_admin and member.email != email %}
<form method="post" action="/teams/{{ team }}/members/{{ member.email }}/remove">
<input type="hidden" name="csrf" value="{{ csrf }}">
<button type="submit" class="secondary outline">Remove</button>
</form>
{%- endif %}
</td>
</tr>
{%- endfor %}
</tbody>
</table>
</section>

<section id="secrets">
<h2>Secrets</h2>
{%- for store in stores %}
<h3>{{ store.name }}</h3>
<table>
<thead><tr><th>Name</th><th>Kind</th><th>Content type</th><th>Version</th><th>Updated</th></tr></thead>
<tbody>
{%- for secret in store.secrets %}
<tr><td>{{ secret.name }}</td><td><small>{{ secret.kind }}</small></td><td><small>{{ secret.content_type }}</small></td><td>v{{ secret.version }}</td><td><small>{{ secret.updated_at }}</small></td></tr>
{%- endfor %}
</tbody>
</table>
{%- endfor %}
{% if not stores %}
<p class="empty">No secrets yet.</p>
{% endif %}
</section>

<section id="activity">
<h2>Activity</h2>
{% if audit %}
<ul class="activity">
{%- for entry in audit %}
<li><code>{{ entry.action }}</code> {{ entry.object }} <small>by {{ entry.actor }}</small></li>
{%- endfor %}
</ul>
{% else %}
<p class="empty">No activity yet.</p>
{% endif %}
</section>
{% endblock %}"##;

const ADMIN: &str = r#"{% extends "base" %}
{% block title %}Administration - Secret store{% endblock %}
{% block content %}
<header class="page-header">
<hgroup>
<h1>Administration</h1>
<p>Users and teams across the server.</p>
</hgroup>
</header>

{% if notice %}
<p class="notice {{ notice_kind }}" role="status">{{ notice }}</p>
{% endif %}

<section>
<h2>Users</h2>
<table>
<thead><tr><th>Email</th><th>Role</th><th>Change</th></tr></thead>
<tbody>
{%- for user in users %}
<tr>
<td>{{ user.email }}</td>
<td><small>{{ user.role }}</small></td>
<td>
<form method="post" action="/admin/users/{{ user.email }}/role" class="inline-form">
<input type="hidden" name="csrf" value="{{ csrf }}">
<select name="role"><option>user</option><option>super_admin</option></select>
<button type="submit" class="secondary outline">Set</button>
</form>
</td>
</tr>
{%- endfor %}
</tbody>
</table>
</section>

<section>
<h2>Teams</h2>
<ul>
{%- for team in teams %}
<li><a href="/teams/{{ team.name }}">{{ team.name }}</a></li>
{%- endfor %}
</ul>
</section>
{% endblock %}"#;

fn environment() -> &'static minijinja::Environment<'static> {
    static ENV: OnceLock<minijinja::Environment<'static>> = OnceLock::new();
    ENV.get_or_init(|| {
        let mut env = minijinja::Environment::new();
        for (name, template) in [
            ("admin", ADMIN),
            ("base", BASE),
            ("dashboard", DASHBOARD),
            ("login", LOGIN),
            ("team", TEAM),
        ] {
            env.add_template(name, template).expect("valid template");
        }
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

/// Builds a `HeaderMap` with one `Set-Cookie` header per value.
///
/// A plain array of `(SET_COOKIE, value)` tuples cannot be used for this:
/// axum's `IntoResponseParts` implementation for arrays inserts each header
/// with `HeaderMap::insert`, so a second `Set-Cookie` silently replaces the
/// first (which dropped the `session` cookie on login).
fn cookie_headers(values: &[String]) -> HeaderMap {
    let mut headers = HeaderMap::new();
    for value in values {
        if let Ok(cookie) = HeaderValue::from_str(value) {
            headers.append(header::SET_COOKIE, cookie);
        }
    }
    headers
}

/// The double-submit CSRF token of a request.
fn csrf_token(headers: &HeaderMap) -> String {
    api::cookies(headers).remove("csrf").unwrap_or_default()
}

/// Checks a submitted form token against the CSRF cookie.
fn check_csrf(headers: &HeaderMap, submitted: &str) -> Result<(), ApiError> {
    let expected = csrf_token(headers);
    if expected.is_empty() || expected != submitted {
        return Err(ApiError::forbidden());
    }
    Ok(())
}

/// Percent-encodes a flash message for a redirect query string.
fn encode(value: &str) -> String {
    let mut out = String::new();
    for byte in value.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                out.push(byte as char)
            }
            b' ' => out.push('+'),
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

/// Formats an epoch timestamp as a local date, e.g. "2026-12-20 01:24".
fn format_time(epoch: u64) -> String {
    match chrono::DateTime::from_timestamp(epoch as i64, 0) {
        Some(time) => time
            .with_timezone(&chrono::Local)
            .format("%Y-%m-%d %H:%M")
            .to_string(),
        None => "-".to_string(),
    }
}

fn redirect_with(path: &str, kind: &str, notice: &str) -> Redirect {
    Redirect::to(&format!("{path}?kind={kind}&notice={}", encode(notice)))
}

#[derive(Deserialize, Default)]
struct NoticeQuery {
    kind: Option<String>,
    notice: Option<String>,
}

impl NoticeQuery {
    fn notice(&self) -> String {
        self.notice.clone().unwrap_or_default()
    }

    fn kind(&self) -> String {
        self.kind.clone().unwrap_or_else(|| "ok".to_string())
    }
}

async fn stylesheet() -> impl IntoResponse {
    (
        [(header::CONTENT_TYPE, "text/css; charset=utf-8")],
        include_str!("../static/pico.min.css"),
    )
}

async fn app_stylesheet() -> impl IntoResponse {
    (
        [(header::CONTENT_TYPE, "text/css; charset=utf-8")],
        include_str!("../static/app.css"),
    )
}

async fn login_page(
    State(state): State<AppState>,
    Query(query): Query<NoticeQuery>,
) -> Result<Response, ApiError> {
    // A fresh double-submit token for the sign-in form.
    let csrf = auth::new_token();
    let html = page(
        "login",
        minijinja::context! {
            csrf => csrf.clone(),
            notice => query.notice(),
            notice_kind => query.kind(),
        },
    )?;
    let cookie = set_cookie(&state, &format!("csrf={csrf}"));
    Ok(([(header::SET_COOKIE, cookie)], html).into_response())
}

#[derive(Deserialize)]
struct LoginForm {
    csrf: String,
    email: String,
    password: String,
}

async fn login_form(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    headers: HeaderMap,
    Form(form): Form<LoginForm>,
) -> Result<Response, ApiError> {
    check_csrf(&headers, &form.csrf)?;
    match api::authenticate(&state, &form.email, &form.password, &ip) {
        Ok(user) => {
            let token = auth::new_token();
            state
                .database
                .create_token(user.id, &auth::token_hash(&token))?;
            let csrf = auth::new_token();
            let cookie = set_cookie(&state, &format!("session={token}"));
            let csrf_cookie = set_cookie(&state, &format!("csrf={csrf}"));
            Ok((
                cookie_headers(&[cookie, csrf_cookie]),
                Redirect::to("/"),
            )
                .into_response())
        }
        Err(error) => Ok(redirect_with("/login", "error", error.message()).into_response()),
    }
}

async fn logout(State(state): State<AppState>, headers: HeaderMap) -> Response {
    if let Some(token) = api::cookies(&headers).remove("session") {
        let _ = state.database.delete_token(&auth::token_hash(&token));
    }
    (
        cookie_headers(&[
            set_cookie(&state, "session=; Max-Age=0"),
            set_cookie(&state, "csrf=; Max-Age=0"),
        ]),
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
            active => "teams",
            email => user.email.clone(),
            is_admin => user.role == "super_admin",
            role => user.role.clone(),
            teams => Serde(teams),
        },
    )
}

async fn team_page(
    State(state): State<AppState>,
    WebUser(user): WebUser,
    Path(name): Path<String>,
    Query(query): Query<NoticeQuery>,
    headers: HeaderMap,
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
    let missing = members
        .iter()
        .filter(|member| member["has_key"] == json!(false))
        .count();

    let mut by_store: std::collections::BTreeMap<String, Vec<serde_json::Value>> =
        std::collections::BTreeMap::new();
    let secrets = state.database.secrets(&format!("team:{team}"))?;
    let secret_count = secrets.len();
    for secret in secrets {
        by_store.entry(secret.store.clone()).or_default().push(json!({
            "name": secret.name,
            "kind": secret.kind,
            "content_type": secret.content_type,
            "version": secret.version,
            "updated_at": format_time(secret.updated_at),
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
            active => "teams",
            audit => Serde(audit),
            can_admin => role == "admin",
            csrf => csrf_token(&headers),
            email => user.email,
            is_admin => user.role == "super_admin",
            members => Serde(members),
            notice => query.notice(),
            notice_kind => query.kind(),
            role => role,
            stores => Serde(stores),
            summary => minijinja::context! {
                members => state.database.members(team)?.len(),
                missing => missing,
                secrets => secret_count,
            },
            team => name,
        },
    )
}

#[derive(Deserialize)]
struct MemberForm {
    csrf: String,
    email: String,
    role: String,
}

#[derive(Deserialize)]
struct CsrfForm {
    csrf: String,
}

async fn add_member(
    State(state): State<AppState>,
    WebUser(user): WebUser,
    Path(name): Path<String>,
    headers: HeaderMap,
    Form(form): Form<MemberForm>,
) -> Result<Redirect, ApiError> {
    check_csrf(&headers, &form.csrf)?;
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

    let result = (|| -> Result<(), ApiError> {
        let member = state
            .database
            .user_by_email(&form.email)?
            .ok_or_else(|| ApiError::bad_request("no such user"))?;
        state.database.add_member(team, member.id, &form.role)?;
        state
            .database
            .audit(&user.email, "add-member", &format!("team:{team}/{}", form.email))?;
        Ok(())
    })();
    Ok(match result {
        Ok(()) => redirect_with(&format!("/teams/{name}"), "ok", &format!("Invited {}", form.email)),
        Err(error) => redirect_with(&format!("/teams/{name}"), "error", error.message()),
    })
}

async fn remove_member(
    State(state): State<AppState>,
    WebUser(user): WebUser,
    Path((name, email)): Path<(String, String)>,
    headers: HeaderMap,
    Form(form): Form<CsrfForm>,
) -> Result<Redirect, ApiError> {
    check_csrf(&headers, &form.csrf)?;
    let team = state
        .database
        .team_id_by_name(&name)?
        .ok_or_else(ApiError::not_found)?;
    if state.database.member_role(team, user.id)?.as_deref() != Some("admin") {
        return Err(ApiError::forbidden());
    }

    let result = (|| -> Result<(), ApiError> {
        let member = state
            .database
            .user_by_email(&email)?
            .ok_or_else(ApiError::not_found)?;
        if member.id == user.id {
            return Err(ApiError::bad_request("admins cannot remove themselves"));
        }
        state.database.remove_member(team, member.id)?;
        // The team key should be rotated after a removal (secretctl team rotate).
        state
            .database
            .audit(&user.email, "remove-member", &format!("team:{team}/{email}"))?;
        Ok(())
    })();
    Ok(match result {
        Ok(()) => redirect_with(
            &format!("/teams/{name}"),
            "ok",
            &format!("Removed {email}; rotate the team key with `secretctl team rotate --team {name}`"),
        ),
        Err(error) => redirect_with(&format!("/teams/{name}"), "error", error.message()),
    })
}

async fn admin_page(
    State(state): State<AppState>,
    WebUser(user): WebUser,
    Query(query): Query<NoticeQuery>,
    headers: HeaderMap,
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
        minijinja::context! {
            active => "admin",
            csrf => csrf_token(&headers),
            email => user.email,
            is_admin => true,
            notice => query.notice(),
            notice_kind => query.kind(),
            teams => Serde(teams),
            users => Serde(users),
        },
    )
}

#[derive(Deserialize)]
struct RoleForm {
    csrf: String,
    role: String,
}

async fn admin_set_role(
    State(state): State<AppState>,
    WebUser(user): WebUser,
    Path(email): Path<String>,
    headers: HeaderMap,
    Form(form): Form<RoleForm>,
) -> Result<Redirect, ApiError> {
    check_csrf(&headers, &form.csrf)?;
    if user.role != "super_admin" {
        return Err(ApiError::forbidden());
    }
    if !matches!(form.role.as_str(), "user" | "super_admin") {
        return Err(ApiError::bad_request("role must be user or super_admin"));
    }
    let result = (|| -> Result<(), ApiError> {
        let target = state
            .database
            .user_by_email(&email)?
            .ok_or_else(ApiError::not_found)?;
        api::check_role_change(&state, &target, &form.role)?;
        state.database.set_user_role(target.id, &form.role)?;
        state
            .database
            .audit(&user.email, "set-role", &format!("user:{email}"))?;
        Ok(())
    })();
    Ok(match result {
        Ok(()) => redirect_with("/admin", "ok", &format!("{email} is now {}", form.role)),
        Err(error) => redirect_with("/admin", "error", error.message()),
    })
}

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/", get(dashboard))
        .route("/login", get(login_page).post(login_form))
        .route("/logout", get(logout))
        .route("/admin", get(admin_page))
        .route("/admin/users/{email}/role", post(admin_set_role))
        .route("/static/app.css", get(app_stylesheet))
        .route("/static/pico.css", get(stylesheet))
        .route("/teams/{team}", get(team_page))
        .route("/teams/{team}/members", post(add_member))
        .route("/teams/{team}/members/{email}/remove", post(remove_member))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checks_the_csrf_cookie() {
        let mut headers = HeaderMap::new();
        headers.insert(
            header::COOKIE,
            "csrf=token; session=x".parse().expect("valid header"),
        );
        assert!(check_csrf(&headers, "token").is_ok());
        assert!(check_csrf(&headers, "other").is_err());
        assert!(check_csrf(&HeaderMap::new(), "token").is_err());
    }

    #[test]
    fn formats_local_dates() {
        // Timezone-independent shape: YYYY-MM-DD HH:MM.
        let formatted = format_time(1_797_723_025);
        assert_eq!(formatted.len(), 16, "{formatted}");
        assert_eq!(formatted.as_bytes()[4], b'-');
        assert_eq!(formatted.as_bytes()[10], b' ');
    }

    #[test]
    fn cookie_headers_keeps_every_cookie() {
        let headers = cookie_headers(&[
            "session=abc; HttpOnly; SameSite=Strict; Path=/; Secure".to_string(),
            "csrf=def; HttpOnly; SameSite=Strict; Path=/; Secure".to_string(),
        ]);
        let values: Vec<&str> = headers
            .get_all(header::SET_COOKIE)
            .iter()
            .map(|value| value.to_str().expect("ASCII cookie"))
            .collect();
        assert_eq!(
            values,
            vec![
                "session=abc; HttpOnly; SameSite=Strict; Path=/; Secure",
                "csrf=def; HttpOnly; SameSite=Strict; Path=/; Secure",
            ]
        );
    }
}
