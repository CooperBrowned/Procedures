//! Resolving a user's role on a procedure (SHR-01, SEC-04). Loads the procedure and its grants
//! from D1, then asks `procedures-core` for the role. Folders are retired (migration 0012).

use crate::db::{all, first, s, User};
use crate::http::ApiError;
use procedures_core::access::{chain_roles, Grant, Level, Principal, Role, Subject};
use procedures_core::workspace::{effective_role, WsRole};
use serde::{Deserialize, Serialize};
use worker::D1Database;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Procedure,
}

impl Kind {
    pub fn as_str(self) -> &'static str {
        match self {
            Kind::Procedure => "procedure",
        }
    }

    /// From the plural path segment (`/api/procedures/…`).
    pub fn from_plural(s: &str) -> Option<Self> {
        match s {
            "procedures" => Some(Kind::Procedure),
            _ => None,
        }
    }

    /// From a stored resource type. Old rows may say `folder` (retired, migration 0012): `None`.
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "procedure" => Some(Kind::Procedure),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct Item {
    pub kind: Kind,
    pub id: String,
    pub name: String,
    pub owner_id: String,
    /// PROC-03: the category of its workspace's tree it's filed under, if any.
    pub category_id: Option<String>,
    pub inactive: bool,
    pub workspace_id: Option<String>,
}

#[derive(Debug, Clone)]
pub struct Access {
    pub item: Item,
    pub role: Role,
    /// The item's workspace, with the user's role there if they are a member (WS-04).
    pub workspace: Option<WsInfo>,
}

#[derive(Deserialize)]
struct ItemRow {
    id: String,
    name: String,
    owner_id: String,
    category_id: Option<String>,
    #[serde(deserialize_with = "crate::db::int_bool")]
    inactive: bool,
    workspace_id: Option<String>,
}

pub async fn load_item(db: &D1Database, kind: Kind, id: &str) -> Result<Option<Item>, ApiError> {
    let sql = match kind {
        Kind::Procedure => "SELECT id, title AS name, owner_id, category_id, inactive, workspace_id FROM procedures WHERE id = ?1",
    };
    let row: Option<ItemRow> = first(db, sql, &[s(id)]).await?;
    Ok(row.map(|r| Item {
        kind,
        id: r.id,
        name: r.name,
        owner_id: r.owner_id,
        category_id: r.category_id,
        inactive: r.inactive,
        workspace_id: r.workspace_id,
    }))
}

/// A workspace as one user sees it.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WsInfo {
    pub id: String,
    pub name: String,
    #[serde(deserialize_with = "crate::db::int_bool")]
    pub personal: bool,
    #[serde(deserialize_with = "crate::db::int_bool")]
    pub archived: bool,
    /// `None` when the user isn't a member.
    pub role: Option<String>,
}

impl WsInfo {
    pub fn ws_role(&self) -> Option<WsRole> {
        self.role.as_deref().and_then(WsRole::parse)
    }
}

pub async fn workspace_for(db: &D1Database, user_id: &str, ws_id: &str) -> Result<Option<WsInfo>, ApiError> {
    first(
        db,
        "SELECT w.id, w.name, (w.personal_owner_id IS NOT NULL) AS personal, w.archived, m.role
         FROM workspaces w LEFT JOIN workspace_members m ON m.workspace_id = w.id AND m.user_id = ?2
         WHERE w.id = ?1",
        &[s(ws_id), s(user_id)],
    )
    .await
}

/// WS-04: require membership at `min` or above. Non-members see "no access" (SHR-04); an
/// archived workspace is read-only (WS-09).
pub async fn require_ws(db: &D1Database, user: &User, ws_id: &str, min: WsRole) -> Result<WsInfo, ApiError> {
    let ws = workspace_for(db, &user.id, ws_id).await?.ok_or_else(ApiError::no_access)?;
    let role = ws.ws_role().ok_or_else(ApiError::no_access)?;
    if role < min {
        return Err(ApiError::new(403, format!("workspace {} access required", min.as_str())));
    }
    if ws.archived && min > WsRole::Viewer {
        return Err(ApiError::new(403, "this workspace is archived, so it's read-only"));
    }
    Ok(ws)
}

/// RUN-04 (amended v0.3): is `user_id` a member of the workspace this procedure is in?
pub async fn in_workspace_of(db: &D1Database, procedure_id: &str, user_id: &str) -> Result<bool, ApiError> {
    #[derive(Deserialize)]
    struct C {
        c: f64,
    }
    let row: Option<C> = first(
        db,
        "SELECT COUNT(*) AS c FROM procedures p JOIN workspace_members m ON m.workspace_id = p.workspace_id WHERE p.id = ?1 AND m.user_id = ?2",
        &[s(procedure_id), s(user_id)],
    )
    .await?;
    Ok(row.is_some_and(|r| r.c > 0.0))
}

/// The user's personal workspace id (WS-03). Made only on request, so many people have none.
pub async fn personal_workspace(db: &D1Database, user_id: &str) -> Result<String, ApiError> {
    #[derive(Deserialize)]
    struct Row {
        id: String,
    }
    first::<Row>(db, "SELECT id FROM workspaces WHERE personal_owner_id = ?1", &[s(user_id)])
        .await?
        .map(|r| r.id)
        .ok_or_else(|| ApiError::new(404, "no_personal_workspace"))
}

#[derive(Deserialize)]
struct GrantRow {
    subject_kind: String,
    subject_id: String,
    role: String,
}

/// Grants on a procedure.
async fn grants_for(db: &D1Database, procedure_id: &str) -> Result<Vec<Grant>, ApiError> {
    let rows: Vec<GrantRow> = all(
        db,
        "SELECT subject_kind, subject_id, role FROM grants WHERE resource_type = 'procedure' AND resource_id = ?1",
        &[s(procedure_id)],
    )
    .await?;
    Ok(rows
        .into_iter()
        .filter_map(|r| Some(Grant { subject: Subject::from_columns(&r.subject_kind, &r.subject_id)?, role: Role::parse(&r.role)? }))
        .collect())
}

pub fn principal(user: &User) -> Principal<'_> {
    Principal { user_id: &user.id, email: &user.email, org_id: user.org_id.as_deref() }
}

/// The user's access to an item, or `None` if it doesn't exist or they can't see it.
pub async fn resolve(db: &D1Database, user: &User, kind: Kind, id: &str) -> Result<Option<Access>, ApiError> {
    let Some(item) = load_item(db, kind, id).await? else { return Ok(None) };
    let grants = grants_for(db, &item.id).await?;
    let chain = chain_roles(&principal(user), &[Level { owner_id: &item.owner_id, grants }]);
    let workspace = match &item.workspace_id {
        Some(w) => workspace_for(db, &user.id, w).await?,
        None => None,
    };
    let ws_role = workspace.as_ref().and_then(WsInfo::ws_role);
    let archived = workspace.as_ref().is_some_and(|w| w.archived);
    // WS-04: membership adds to item grants; WS-09: archived workspaces are read-only.
    let Some(role) = effective_role(ws_role, chain[0]).map(|r| if archived { r.min(Role::Viewer) } else { r }) else { return Ok(None) };
    Ok(Some(Access { item, role, workspace }))
}

/// Require at least `min` on the item. Missing and private items look the same (SHR-04).
pub async fn require(db: &D1Database, user: &User, kind: Kind, id: &str, min: Role) -> Result<Access, ApiError> {
    let access = resolve(db, user, kind, id).await?.ok_or_else(ApiError::no_access)?;
    if access.role < min {
        return Err(ApiError::new(403, format!("{} access required", min.as_str())));
    }
    Ok(access)
}

/// SQL matching grants (`g`) that apply to the user directly: by user ID (?1), pending email
/// (?2) or org (?3). "Everyone" grants are link sharing and are not listed (SHR-07, UI-07).
pub const GRANT_MATCHES_ME: &str =
    "((g.subject_kind = 'user' AND g.subject_id = ?1) OR (g.subject_kind = 'email' AND g.subject_id = ?2) OR (g.subject_kind = 'org' AND g.subject_id = ?3))";
