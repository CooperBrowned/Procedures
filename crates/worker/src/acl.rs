//! Resolving a user's role on a procedure or folder (SHR-01, SEC-04). Loads the item, its
//! folder chain and every grant along it from D1, then asks `procedures-core` for the role.

use crate::db::{all, first, placeholders, s, User};
use crate::http::ApiError;
use procedures_core::access::{chain_roles, Grant, Level, Principal, Role, Subject};
use procedures_core::workspace::{effective_role, WsRole};
use serde::{Deserialize, Serialize};
use worker::D1Database;

/// [ASSUMED] Folders nest at most this deep; also bounds the recursive queries.
pub const MAX_FOLDER_DEPTH: usize = 32;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Procedure,
    Folder,
}

impl Kind {
    pub fn as_str(self) -> &'static str {
        match self {
            Kind::Procedure => "procedure",
            Kind::Folder => "folder",
        }
    }

    /// From the plural path segment (`/api/procedures/…`, `/api/folders/…`).
    pub fn from_plural(s: &str) -> Option<Self> {
        match s {
            "procedures" => Some(Kind::Procedure),
            "folders" => Some(Kind::Folder),
            _ => None,
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "procedure" => Some(Kind::Procedure),
            "folder" => Some(Kind::Folder),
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
    /// Containing folder (`None` = the workspace root).
    pub parent_id: Option<String>,
    pub inactive: bool,
    pub workspace_id: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Crumb {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Clone)]
pub struct Access {
    pub item: Item,
    pub role: Role,
    /// The item's workspace, with the user's role there if they are a member (WS-04).
    pub workspace: Option<WsInfo>,
    /// Ancestor folders the user can see, root first (SHR-04: no names of hidden folders).
    pub breadcrumb: Vec<Crumb>,
}

#[derive(Deserialize)]
struct ItemRow {
    id: String,
    name: String,
    owner_id: String,
    parent_id: Option<String>,
    #[serde(deserialize_with = "crate::db::int_bool")]
    inactive: bool,
    workspace_id: Option<String>,
}

pub async fn load_item(db: &D1Database, kind: Kind, id: &str) -> Result<Option<Item>, ApiError> {
    let sql = match kind {
        Kind::Procedure => {
            "SELECT id, title AS name, owner_id, folder_id AS parent_id, inactive, workspace_id FROM procedures WHERE id = ?1"
        }
        Kind::Folder => "SELECT id, name, owner_id, parent_id, inactive, workspace_id FROM folders WHERE id = ?1",
    };
    let row: Option<ItemRow> = first(db, sql, &[s(id)]).await?;
    Ok(row.map(|r| Item {
        kind,
        id: r.id,
        name: r.name,
        owner_id: r.owner_id,
        parent_id: r.parent_id,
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

#[derive(Debug, Clone, Deserialize)]
pub struct FolderRow {
    pub id: String,
    pub name: String,
    pub owner_id: String,
}

/// `start` and every folder above it, nearest first. Bounded, so a corrupt cycle can't loop.
pub async fn folder_chain(db: &D1Database, start: Option<&str>) -> Result<Vec<FolderRow>, ApiError> {
    let Some(start) = start else { return Ok(Vec::new()) };
    all(
        db,
        &format!(
            "WITH RECURSIVE chain(id, name, owner_id, parent_id, depth) AS (
               SELECT id, name, owner_id, parent_id, 0 FROM folders WHERE id = ?1
               UNION ALL
               SELECT f.id, f.name, f.owner_id, f.parent_id, c.depth + 1 FROM folders f JOIN chain c ON f.id = c.parent_id
               WHERE c.depth < {MAX_FOLDER_DEPTH}
             )
             SELECT id, name, owner_id, parent_id FROM chain ORDER BY depth"
        ),
        &[s(start)],
    )
    .await
}

#[derive(Deserialize)]
struct GrantRow {
    resource_type: String,
    resource_id: String,
    subject_kind: String,
    subject_id: String,
    role: String,
}

/// Grants on `procedure_id` (if any) and on each of `folder_ids`, keyed by (kind, id).
async fn grants_for(db: &D1Database, procedure_id: Option<&str>, folder_ids: &[&str]) -> Result<Vec<(Kind, String, Grant)>, ApiError> {
    let mut args = vec![s(procedure_id.unwrap_or(""))];
    args.extend(folder_ids.iter().map(|id| s(id)));
    let sql = format!(
        "SELECT resource_type, resource_id, subject_kind, subject_id, role FROM grants
         WHERE (resource_type = 'procedure' AND resource_id = ?1) OR (resource_type = 'folder' AND resource_id IN ({}))",
        if folder_ids.is_empty() { "NULL".to_string() } else { placeholders(2, folder_ids.len()) }
    );
    let rows: Vec<GrantRow> = all(db, &sql, &args).await?;
    Ok(rows
        .into_iter()
        .filter_map(|r| {
            let grant = Grant { subject: Subject::from_columns(&r.subject_kind, &r.subject_id)?, role: Role::parse(&r.role)? };
            Some((Kind::parse(&r.resource_type)?, r.resource_id, grant))
        })
        .collect())
}

pub fn principal(user: &User) -> Principal<'_> {
    Principal { user_id: &user.id, email: &user.email, org_id: user.org_id.as_deref() }
}

/// The user's access to an item, or `None` if it doesn't exist or they can't see it.
pub async fn resolve(db: &D1Database, user: &User, kind: Kind, id: &str) -> Result<Option<Access>, ApiError> {
    let Some(item) = load_item(db, kind, id).await? else { return Ok(None) };
    let ancestors = folder_chain(db, item.parent_id.as_deref()).await?;

    let mut folder_ids: Vec<&str> = ancestors.iter().map(|f| f.id.as_str()).collect();
    if kind == Kind::Folder {
        folder_ids.insert(0, &item.id);
    }
    let grants = grants_for(db, (kind == Kind::Procedure).then_some(item.id.as_str()), &folder_ids).await?;
    let grants_on = |k: Kind, id: &str| grants.iter().filter(|(gk, gid, _)| *gk == k && gid == id).map(|(_, _, g)| g.clone()).collect();

    let mut levels = vec![Level { owner_id: &item.owner_id, grants: grants_on(kind, &item.id) }];
    levels.extend(ancestors.iter().map(|f| Level { owner_id: &f.owner_id, grants: grants_on(Kind::Folder, &f.id) }));
    let chain = chain_roles(&principal(user), &levels);
    let workspace = match &item.workspace_id {
        Some(w) => workspace_for(db, &user.id, w).await?,
        None => None,
    };
    let ws_role = workspace.as_ref().and_then(WsInfo::ws_role);
    let archived = workspace.as_ref().is_some_and(|w| w.archived);
    // WS-04: membership adds to item grants; WS-09: archived workspaces are read-only.
    let roles: Vec<Option<Role>> =
        chain.iter().map(|r| effective_role(ws_role, *r).map(|r| if archived { r.min(Role::Viewer) } else { r })).collect();

    let Some(role) = roles[0] else { return Ok(None) };
    let breadcrumb = ancestors
        .iter()
        .zip(&roles[1..])
        .take_while(|(_, r)| r.is_some())
        .map(|(f, _)| Crumb { id: f.id.clone(), name: f.name.clone() })
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();
    Ok(Some(Access { item, role, workspace, breadcrumb }))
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

/// Recursive CTE `acc(id)`: folders the user owns or was given, and everything inside them.
pub fn accessible_folders_cte() -> String {
    format!(
        "acc(id, depth) AS (
           SELECT id, 0 FROM folders WHERE owner_id = ?1
           UNION
           SELECT id, 0 FROM folders WHERE workspace_id IN (SELECT workspace_id FROM workspace_members WHERE user_id = ?1)
           UNION
           SELECT g.resource_id, 0 FROM grants g WHERE g.resource_type = 'folder' AND {GRANT_MATCHES_ME}
           UNION
           SELECT f.id, acc.depth + 1 FROM folders f JOIN acc ON f.parent_id = acc.id WHERE acc.depth < {MAX_FOLDER_DEPTH}
         )"
    )
}
