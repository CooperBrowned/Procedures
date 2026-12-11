//! Workspaces (§20): roles, the last-admin rule and invite links. Pure functions; the Worker
//! loads memberships from D1 and asks these.

use crate::access::Role;
use serde::{Deserialize, Serialize};
use thiserror::Error;

pub const MAX_NAME_CHARS: usize = 100;

/// WS-04. Ordered: Viewer < Editor < Admin.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WsRole {
    Viewer,
    Editor,
    Admin,
}

impl WsRole {
    pub fn as_str(self) -> &'static str {
        match self {
            WsRole::Viewer => "viewer",
            WsRole::Editor => "editor",
            WsRole::Admin => "admin",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "viewer" => Some(WsRole::Viewer),
            "editor" => Some(WsRole::Editor),
            "admin" => Some(WsRole::Admin),
            _ => None,
        }
    }

    /// The role this gives on every procedure and folder in the workspace (WS-04). Admins are
    /// editors of content; ownership (transfer) stays with the item's owner.
    pub fn item_role(self) -> Role {
        match self {
            WsRole::Viewer => Role::Viewer,
            WsRole::Editor | WsRole::Admin => Role::Editor,
        }
    }
}

/// WS-04: effective role = highest of the workspace role and any item-level grant.
pub fn effective_role(workspace: Option<WsRole>, item: Option<Role>) -> Option<Role> {
    match (workspace.map(WsRole::item_role), item) {
        (Some(a), Some(b)) => Some(a.max(b)),
        (a, b) => a.or(b),
    }
}

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum MemberError {
    #[error("a workspace must keep at least one admin")]
    LastAdmin,
    #[error("your personal workspace can't have other members")]
    Personal,
    #[error("admin can only be given by an admin, to someone who is already a member")]
    AdminByHand,
}

/// WS-05: would this change leave the workspace without an admin? `admins` is the current
/// number of admins; `target_is_admin` whether the member being changed is one; `new_role`
/// is `None` when they are being removed or are leaving.
pub fn check_admin_change(admins: usize, target_is_admin: bool, new_role: Option<WsRole>) -> Result<(), MemberError> {
    let loses_admin = target_is_admin && new_role != Some(WsRole::Admin);
    if loses_admin && admins <= 1 {
        return Err(MemberError::LastAdmin);
    }
    Ok(())
}

/// The fields of an invite link that decide whether it can be used (WS-06).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InviteLink {
    pub role: WsRole,
    pub expires_ms: Option<u64>,
    pub max_uses: Option<u64>,
    pub uses: u64,
    /// Exact email domain the joiner must have, lowercase.
    pub domain: Option<String>,
    pub revoked: bool,
}

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum InviteError {
    #[error("invite links can only give editor or viewer")]
    AdminLink,
    #[error("this invite link has been turned off")]
    Revoked,
    #[error("this invite link has expired")]
    Expired,
    #[error("this invite link has been used as many times as it allows")]
    UsedUp,
    #[error("this invite link is only for @{0} addresses")]
    WrongDomain(String),
    #[error("an invite link's limit must be at least one use")]
    BadLimit,
}

impl InviteLink {
    /// WS-06: a link can never grant admin.
    pub fn validate_new(&self) -> Result<(), InviteError> {
        if self.role == WsRole::Admin {
            return Err(InviteError::AdminLink);
        }
        if self.max_uses == Some(0) {
            return Err(InviteError::BadLimit);
        }
        Ok(())
    }

    /// WS-06: can `email` join with this link at `now_ms`?
    pub fn check_use(&self, email: &str, now_ms: u64) -> Result<(), InviteError> {
        self.validate_new()?;
        if self.revoked {
            return Err(InviteError::Revoked);
        }
        if self.expires_ms.is_some_and(|e| now_ms >= e) {
            return Err(InviteError::Expired);
        }
        if self.max_uses.is_some_and(|m| self.uses >= m) {
            return Err(InviteError::UsedUp);
        }
        if let Some(d) = &self.domain {
            let have = email.rsplit_once('@').map(|(_, d)| d).unwrap_or("");
            if !have.eq_ignore_ascii_case(d) {
                return Err(InviteError::WrongDomain(d.clone()));
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ws_04_effective_role_is_the_highest() {
        assert_eq!(effective_role(Some(WsRole::Viewer), None), Some(Role::Viewer));
        assert_eq!(effective_role(Some(WsRole::Admin), None), Some(Role::Editor));
        assert_eq!(effective_role(Some(WsRole::Viewer), Some(Role::Editor)), Some(Role::Editor));
        assert_eq!(effective_role(Some(WsRole::Editor), Some(Role::Owner)), Some(Role::Owner));
        assert_eq!(effective_role(None, Some(Role::Viewer)), Some(Role::Viewer));
        assert_eq!(effective_role(None, None), None);
    }

    #[test]
    fn ws_05_last_admin_stays() {
        assert_eq!(check_admin_change(1, true, None), Err(MemberError::LastAdmin));
        assert_eq!(check_admin_change(1, true, Some(WsRole::Editor)), Err(MemberError::LastAdmin));
        assert_eq!(check_admin_change(1, true, Some(WsRole::Admin)), Ok(()));
        assert_eq!(check_admin_change(2, true, None), Ok(()));
        assert_eq!(check_admin_change(1, false, None), Ok(()));
    }

    fn link() -> InviteLink {
        InviteLink {
            role: WsRole::Editor,
            expires_ms: Some(1_000),
            max_uses: Some(2),
            uses: 0,
            domain: Some("umd.edu".into()),
            revoked: false,
        }
    }

    #[test]
    fn ws_06_invite_links() {
        assert_eq!(link().check_use("a@UMD.edu", 10), Ok(()));
        assert_eq!(link().check_use("a@terpmail.umd.edu", 10), Err(InviteError::WrongDomain("umd.edu".into())));
        assert_eq!(link().check_use("a@umd.edu", 1_000), Err(InviteError::Expired));
        assert_eq!(InviteLink { uses: 2, ..link() }.check_use("a@umd.edu", 10), Err(InviteError::UsedUp));
        assert_eq!(InviteLink { revoked: true, ..link() }.check_use("a@umd.edu", 10), Err(InviteError::Revoked));
        assert_eq!(InviteLink { role: WsRole::Admin, ..link() }.validate_new(), Err(InviteError::AdminLink));
        assert_eq!(InviteLink { max_uses: Some(0), ..link() }.validate_new(), Err(InviteError::BadLimit));
        let open = InviteLink { expires_ms: None, max_uses: None, domain: None, ..link() };
        assert_eq!(open.check_use("anyone@gmail.com", u64::MAX), Ok(()));
    }
}
