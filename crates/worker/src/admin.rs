//! Admin API (ORG-01..06, SEC-10). Admins manage orgs, their email domains and other admins.
//! Being an admin grants no access to any procedure, folder or run (ORG-06).

use crate::auth::require_user;
use crate::db::{audit, d1, n, s, stmt, User};
use crate::http::{self, ApiError};
use crate::util::{new_id, now_ms};
use procedures_core::access::{is_initial_admin, normalize_domain};
use procedures_core::text::{clean, Field};
use serde::{Deserialize, Serialize};
use worker::{D1Database, Env, Request, Response};

/// SEC-10: every admin endpoint starts here.
pub(crate) async fn require_admin(req: &Request, env: &Env) -> Result<User, ApiError> {
    let user = require_user(req, env).await?;
    if user.is_admin {
        Ok(user)
    } else {
        Err(ApiError::forbidden())
    }
}

fn config_admins(env: &Env) -> String {
    env.var("INITIAL_ADMIN_EMAILS").map(|v| v.to_string()).unwrap_or_default()
}

#[derive(Serialize)]
struct Org {
    id: String,
    name: String,
    created_ms: u64,
    domains: Vec<String>,
    member_count: u64,
}

#[derive(Deserialize)]
struct OrgRow {
    id: String,
    name: String,
    created_ms: f64,
    member_count: f64,
}

#[derive(Deserialize)]
struct DomainRow {
    domain: String,
    org_id: String,
}

async fn load_orgs(db: &D1Database) -> Result<Vec<Org>, ApiError> {
    let orgs: Vec<OrgRow> = stmt(
        db,
        "SELECT o.id, o.name, o.created_ms, (SELECT COUNT(*) FROM users u WHERE u.org_id = o.id) AS member_count FROM orgs o ORDER BY o.name",
        &[],
    )?
    .all()
    .await?
    .results()?;
    let domains: Vec<DomainRow> = stmt(db, "SELECT domain, org_id FROM org_domains ORDER BY domain", &[])?.all().await?.results()?;
    Ok(orgs
        .into_iter()
        .map(|o| Org {
            domains: domains.iter().filter(|d| d.org_id == o.id).map(|d| d.domain.clone()).collect(),
            id: o.id,
            name: o.name,
            created_ms: o.created_ms as u64,
            member_count: o.member_count as u64,
        })
        .collect())
}

async fn load_org(db: &D1Database, id: &str) -> Result<Org, ApiError> {
    load_orgs(db).await?.into_iter().find(|o| o.id == id).ok_or_else(ApiError::not_found)
}

fn parse_domain(raw: &str) -> Result<String, ApiError> {
    normalize_domain(raw).ok_or_else(|| ApiError::bad_request(format!("\"{raw}\" is not a valid domain")))
}

/// ORG-01: a domain belongs to at most one org.
async fn ensure_domain_free(db: &D1Database, domain: &str) -> Result<(), ApiError> {
    #[derive(Deserialize)]
    struct Row {
        name: String,
    }
    let taken: Option<Row> =
        stmt(db, "SELECT o.name FROM org_domains d JOIN orgs o ON o.id = d.org_id WHERE d.domain = ?1", &[s(domain)])?.first(None).await?;
    match taken {
        Some(r) => Err(ApiError::new(409, format!("{domain} already belongs to {}", r.name))),
        None => Ok(()),
    }
}

/// GET /api/admin/orgs
pub async fn list_orgs(req: &Request, env: &Env) -> Result<Response, ApiError> {
    require_admin(req, env).await?;
    http::json(&load_orgs(&d1(env)?).await?)
}

#[derive(Serialize, Deserialize)]
struct WorkspaceRow {
    id: String,
    name: String,
    #[serde(deserialize_with = "crate::db::int_bool")]
    personal: bool,
    #[serde(deserialize_with = "crate::db::int_bool")]
    archived: bool,
    members: f64,
    procedures: f64,
    image_bytes: f64,
    created_ms: f64,
}

/// GET /api/admin/workspaces — WS-12: names, member counts and storage, never contents (ORG-06).
pub async fn list_workspaces(req: &Request, env: &Env) -> Result<Response, ApiError> {
    require_admin(req, env).await?;
    let db = d1(env)?;
    let rows: Vec<WorkspaceRow> = crate::db::all(
        &db,
        "SELECT w.id, w.name, (w.personal_owner_id IS NOT NULL) AS personal, w.archived, w.created_ms,
                (SELECT COUNT(*) FROM workspace_members m WHERE m.workspace_id = w.id) AS members,
                (SELECT COUNT(*) FROM procedures p WHERE p.workspace_id = w.id) AS procedures,
                COALESCE((SELECT SUM(i.bytes) FROM images i WHERE i.sha256 IN (
                   SELECT r.sha256 FROM image_refs r JOIN procedures p ON p.id = r.procedure_id WHERE p.workspace_id = w.id)), 0) AS image_bytes
         FROM workspaces w
         ORDER BY personal, w.archived, w.name COLLATE NOCASE",
        &[],
    )
    .await?;
    http::json(&rows)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CreateOrg {
    name: String,
    domains: Vec<String>,
}

/// POST /api/admin/orgs
pub async fn create_org(req: Request, env: &Env) -> Result<Response, ApiError> {
    let admin = require_admin(&req, env).await?;
    let body: CreateOrg = http::read_json(req).await?;
    let name = clean(Field::OrgName, &body.name).map_err(|e| ApiError::bad_request(e.to_string()))?;
    if body.domains.is_empty() || body.domains.len() > 50 {
        return Err(ApiError::bad_request("an org needs between 1 and 50 domains"));
    }
    let mut domains: Vec<String> = body.domains.iter().map(|d| parse_domain(d)).collect::<Result<_, _>>()?;
    domains.sort();
    domains.dedup();

    let db = d1(env)?;
    for d in &domains {
        ensure_domain_free(&db, d).await?;
    }
    let id = new_id()?;
    let now = now_ms();
    let mut batch = vec![stmt(&db, "INSERT INTO orgs (id, name, created_ms) VALUES (?1, ?2, ?3)", &[s(&id), s(&name), n(now)])?];
    for d in &domains {
        batch.push(stmt(&db, "INSERT INTO org_domains (domain, org_id) VALUES (?1, ?2)", &[s(d), s(&id)])?);
        // ORG-04: existing users on the domain join immediately.
        batch.push(stmt(&db, "UPDATE users SET org_id = ?1 WHERE email_domain = ?2", &[s(&id), s(d)])?);
    }
    batch.push(audit(&db, now, Some(&admin.id), "org.created", "org", &id, None, serde_json::json!({ "name": name, "domains": domains }))?);
    db.batch(batch).await?;
    Ok(http::json(&load_org(&db, &id).await?)?.with_status(201))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RenameOrg {
    name: String,
}

/// PATCH /api/admin/orgs/{id}
pub async fn rename_org(req: Request, env: &Env, org_id: &str) -> Result<Response, ApiError> {
    let admin = require_admin(&req, env).await?;
    let body: RenameOrg = http::read_json(req).await?;
    let name = clean(Field::OrgName, &body.name).map_err(|e| ApiError::bad_request(e.to_string()))?;
    let db = d1(env)?;
    load_org(&db, org_id).await?;
    let now = now_ms();
    db.batch(vec![
        stmt(&db, "UPDATE orgs SET name = ?2 WHERE id = ?1", &[s(org_id), s(&name)])?,
        audit(&db, now, Some(&admin.id), "org.renamed", "org", org_id, None, serde_json::json!({ "name": name }))?,
    ])
    .await?;
    http::json(&load_org(&db, org_id).await?)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AddDomain {
    domain: String,
}

/// POST /api/admin/orgs/{id}/domains
pub async fn add_domain(req: Request, env: &Env, org_id: &str) -> Result<Response, ApiError> {
    let admin = require_admin(&req, env).await?;
    let body: AddDomain = http::read_json(req).await?;
    let domain = parse_domain(&body.domain)?;
    let db = d1(env)?;
    load_org(&db, org_id).await?;
    ensure_domain_free(&db, &domain).await?;
    let now = now_ms();
    db.batch(vec![
        stmt(&db, "INSERT INTO org_domains (domain, org_id) VALUES (?1, ?2)", &[s(&domain), s(org_id)])?,
        stmt(&db, "UPDATE users SET org_id = ?1 WHERE email_domain = ?2", &[s(org_id), s(&domain)])?,
        audit(&db, now, Some(&admin.id), "org.domain_added", "org", org_id, None, serde_json::json!({ "domain": domain }))?,
    ])
    .await?;
    http::json(&load_org(&db, org_id).await?)
}

/// DELETE /api/admin/orgs/{id}/domains/{domain}. Removes the mapping only; users on that
/// domain leave the org and lose its org-wide grants (ORG-04).
pub async fn remove_domain(req: Request, env: &Env, org_id: &str, raw_domain: &str) -> Result<Response, ApiError> {
    let admin = require_admin(&req, env).await?;
    let domain = parse_domain(raw_domain)?;
    let db = d1(env)?;
    let org = load_org(&db, org_id).await?;
    if !org.domains.contains(&domain) {
        return Err(ApiError::not_found());
    }
    if org.domains.len() == 1 {
        return Err(ApiError::new(409, "an org must keep at least one domain"));
    }
    let now = now_ms();
    db.batch(vec![
        stmt(&db, "DELETE FROM org_domains WHERE domain = ?1 AND org_id = ?2", &[s(&domain), s(org_id)])?,
        stmt(&db, "UPDATE users SET org_id = NULL WHERE email_domain = ?1 AND org_id = ?2", &[s(&domain), s(org_id)])?,
        audit(&db, now, Some(&admin.id), "org.domain_removed", "org", org_id, None, serde_json::json!({ "domain": domain }))?,
    ])
    .await?;
    http::json(&load_org(&db, org_id).await?)
}

#[derive(Serialize)]
struct AdminUser {
    #[serde(flatten)]
    user: User,
    /// Admin via INITIAL_ADMIN_EMAILS; can only be changed in deploy config.
    config_admin: bool,
}

/// GET /api/admin/users?q=
pub async fn list_users(req: &Request, env: &Env) -> Result<Response, ApiError> {
    require_admin(req, env).await?;
    let url = req.url()?;
    let q = url.query_pairs().find(|(k, _)| k == "q").map(|(_, v)| v.trim().to_string()).unwrap_or_default();
    if q.chars().count() > 100 {
        return Err(ApiError::bad_request("search is too long"));
    }
    let like = format!("%{}%", q.replace('\\', "\\\\").replace('%', "\\%").replace('_', "\\_"));
    let db = d1(env)?;
    let users: Vec<User> = stmt(
        &db,
        &format!(
            "SELECT {} FROM users u LEFT JOIN orgs o ON o.id = u.org_id \
             WHERE u.email LIKE ?1 ESCAPE '\\' OR u.display_name LIKE ?1 ESCAPE '\\' \
             ORDER BY u.is_admin DESC, u.email LIMIT 50",
            crate::db::USER_COLUMNS
        ),
        &[s(&like)],
    )?
    .all()
    .await?
    .results()?;
    let configured = config_admins(env);
    let out: Vec<AdminUser> =
        users.into_iter().map(|u| AdminUser { config_admin: is_initial_admin(&configured, &u.email), user: u }).collect();
    http::json(&out)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SetAdmin {
    is_admin: bool,
}

/// PUT /api/admin/users/{id}/admin
pub async fn set_admin(req: Request, env: &Env, user_id: &str) -> Result<Response, ApiError> {
    let admin = require_admin(&req, env).await?;
    let body: SetAdmin = http::read_json(req).await?;
    let db = d1(env)?;
    let target: Option<User> = stmt(
        &db,
        &format!("SELECT {} FROM users u LEFT JOIN orgs o ON o.id = u.org_id WHERE u.id = ?1", crate::db::USER_COLUMNS),
        &[s(user_id)],
    )?
    .first(None)
    .await?;
    let target = target.ok_or_else(ApiError::not_found)?;
    if !body.is_admin && is_initial_admin(&config_admins(env), &target.email) {
        return Err(ApiError::new(409, "this admin is set in deploy config (INITIAL_ADMIN_EMAILS) and can't be revoked here"));
    }
    if !body.is_admin && target.is_admin {
        #[derive(Deserialize)]
        struct Count {
            c: f64,
        }
        let admins: Option<Count> = stmt(&db, "SELECT COUNT(*) AS c FROM users WHERE is_admin = 1", &[])?.first(None).await?;
        if admins.map_or(0.0, |c| c.c) <= 1.0 {
            return Err(ApiError::new(409, "can't revoke the last admin"));
        }
    }
    if target.is_admin != body.is_admin {
        let now = now_ms();
        let action = if body.is_admin { "admin.granted" } else { "admin.revoked" };
        db.batch(vec![
            stmt(&db, "UPDATE users SET is_admin = ?2 WHERE id = ?1", &[s(user_id), n(body.is_admin as u64)])?,
            audit(&db, now, Some(&admin.id), action, "user", user_id, None, serde_json::json!({}))?,
        ])
        .await?;
    }
    let configured = config_admins(env);
    http::json(&AdminUser { config_admin: is_initial_admin(&configured, &target.email), user: User { is_admin: body.is_admin, ..target } })
}
