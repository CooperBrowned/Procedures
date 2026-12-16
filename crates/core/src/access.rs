//! Roles, grants and org membership (§4, §5). Pure functions: the Worker loads the grants on
//! the item's folder path from D1 and asks this module for the effective role.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    Viewer,
    Editor,
    Owner,
}

impl Role {
    pub fn can_edit(self) -> bool {
        self >= Role::Editor
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Role::Viewer => "viewer",
            Role::Editor => "editor",
            Role::Owner => "owner",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "viewer" => Some(Role::Viewer),
            "editor" => Some(Role::Editor),
            "owner" => Some(Role::Owner),
            _ => None,
        }
    }
}

/// Who a grant applies to (SHR-02).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "id", rename_all = "snake_case")]
pub enum Subject {
    User(String),
    /// Pending grant for an email with no account yet (SHR-03). Matched case-insensitively.
    Email(String),
    Org(String),
    /// Any signed-in user. Always clamped to Viewer.
    Everyone,
}

impl Subject {
    /// From the `grants.subject_kind` / `subject_id` columns.
    pub fn from_columns(kind: &str, id: &str) -> Option<Self> {
        match kind {
            "user" => Some(Subject::User(id.to_string())),
            "email" => Some(Subject::Email(id.to_string())),
            "org" => Some(Subject::Org(id.to_string())),
            "everyone" => Some(Subject::Everyone),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Grant {
    pub subject: Subject,
    pub role: Role,
}

/// One level of an item's location: the item itself, then each ancestor folder up to the root.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Level<'a> {
    pub owner_id: &'a str,
    pub grants: Vec<Grant>,
}

/// The role the principal has at each level of `levels` (item first, then ancestors).
/// Level `i` inherits grants from every level above it (SHR-01). Its own owner is Owner;
/// owners of folders above it are Editors, since each item has exactly one owner (§5.1).
/// Used for the item's role (`[0]`) and to decide which ancestors appear in a breadcrumb.
pub fn chain_roles(p: &Principal<'_>, levels: &[Level<'_>]) -> Vec<Option<Role>> {
    let mut out = vec![None; levels.len()];
    let mut inherited: Option<Role> = None;
    for i in (0..levels.len()).rev() {
        let level = &levels[i];
        let from_grants = level.grants.iter().filter_map(|g| grant_role(p, g)).max();
        let here = inherited.max(from_grants);
        out[i] = if level.owner_id == p.user_id { Some(Role::Owner) } else { here };
        let as_ancestor = if level.owner_id == p.user_id { Some(Role::Editor) } else { None };
        inherited = here.max(as_ancestor);
    }
    out
}

fn grant_role(p: &Principal<'_>, g: &Grant) -> Option<Role> {
    let applies = match &g.subject {
        Subject::User(id) => id == p.user_id,
        Subject::Email(e) => e.eq_ignore_ascii_case(p.email),
        Subject::Org(o) => p.org_id == Some(o.as_str()),
        Subject::Everyone => true,
    };
    applies.then(|| match g.subject {
        // SHR-02: "everyone" is view-only.
        Subject::Everyone => Role::Viewer,
        // Ownership comes only from the owner column; a grant can't make an owner.
        _ => g.role.min(Role::Editor),
    })
}

/// The requesting user, as the server knows them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Principal<'a> {
    pub user_id: &'a str,
    pub email: &'a str,
    pub org_id: Option<&'a str>,
}

/// SHR-01: effective role on an item = highest role from any grant on it or any ancestor
/// folder. Admin status is deliberately not an input (ORG-06).
pub fn effective_role(p: &Principal<'_>, levels: &[Level<'_>]) -> Option<Role> {
    chain_roles(p, levels).first().copied().flatten()
}

/// The lowercased domain part of an email, or `None` if it isn't shaped like one.
pub fn email_domain(email: &str) -> Option<String> {
    let (local, domain) = email.rsplit_once('@')?;
    if local.is_empty() || domain.is_empty() || domain.starts_with('.') || domain.ends_with('.') || !domain.contains('.') {
        return None;
    }
    Some(domain.to_ascii_lowercase())
}

/// Normalize a domain an admin types for an org (ORG-01): lowercase, trimmed, no leading `@`.
pub fn normalize_domain(input: &str) -> Option<String> {
    let d = input.trim().trim_start_matches('@').to_ascii_lowercase();
    let ok = d.len() <= 253
        && d.contains('.')
        && d.split('.').all(|l| {
            !l.is_empty()
                && l.len() <= 63
                && l.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
                && !l.starts_with('-')
                && !l.ends_with('-')
        });
    ok.then_some(d)
}

/// ORG-01: exact domain match, no subdomain or PSL inference. `org_domains` is (org_id, domain).
pub fn org_for_email<'a>(email: &str, org_domains: impl IntoIterator<Item = (&'a str, &'a str)>) -> Option<&'a str> {
    let domain = email_domain(email)?;
    org_domains.into_iter().find(|(_, d)| d.eq_ignore_ascii_case(&domain)).map(|(o, _)| o)
}

/// ORG-05: deploy config names the initial admins as a comma-separated list of emails.
pub fn is_initial_admin(configured: &str, email: &str) -> bool {
    configured.split(',').map(str::trim).any(|e| !e.is_empty() && e.eq_ignore_ascii_case(email))
}

/// AUTH-09: is a new account's email on the sign-up allowlist? Entries are comma-separated exact
/// emails or `@domain`s (exact domain match, like ORG-01). An empty list restricts nothing; the
/// caller treats that as "anyone may sign up".
pub fn signup_listed(configured: &str, email: &str) -> bool {
    let Some(domain) = email_domain(email) else { return false };
    configured.split(',').map(str::trim).filter(|e| !e.is_empty()).any(|entry| match entry.strip_prefix('@') {
        Some(d) => d.eq_ignore_ascii_case(&domain),
        None => entry.eq_ignore_ascii_case(email),
    })
}

/// AUTH-09: an allowlist with no entries (unset, blank or only commas) means sign-up is open.
pub fn signup_restricted(configured: &str) -> bool {
    configured.split(',').any(|e| !e.trim().is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn auth_09_signup_allowlist_matching() {
        let list = " alice@outside.test , @Example.TEST,,";
        assert!(signup_restricted(list));
        assert!(signup_listed(list, "alice@outside.test"));
        assert!(signup_listed(list, "ALICE@Outside.test"));
        assert!(signup_listed(list, "anyone@example.test"));
        assert!(!signup_listed(list, "bob@outside.test"));
        // Exact domains only: no subdomains, no suffix tricks.
        assert!(!signup_listed(list, "a@sub.example.test"));
        assert!(!signup_listed(list, "a@evilexample.test"));
        assert!(!signup_listed(list, "a@example.test.evil.com"));
        assert!(!signup_listed(list, "not-an-email"));
        assert!(!signup_listed("@", "a@example.test"));
        assert!(!signup_restricted(""));
        assert!(!signup_restricted(" , ,"));
    }

    const UMD: [(&str, &str); 2] = [("umd", "umd.edu"), ("umd", "terpmail.umd.edu")];

    #[test]
    fn org_01_exact_domain_matching() {
        assert_eq!(org_for_email("a@umd.edu", UMD), Some("umd"));
        assert_eq!(org_for_email("a@TerpMail.UMD.edu", UMD), Some("umd"));
        assert_eq!(org_for_email("a@x.umd.edu", UMD), None);
        assert_eq!(org_for_email("a@umd.edu.evil.com", UMD), None);
    }

    #[test]
    fn org_03_consumer_domains_form_no_org() {
        assert_eq!(org_for_email("a@gmail.com", UMD), None);
        assert_eq!(org_for_email("b@gmail.com", UMD), None);
    }

    #[test]
    fn org_05_initial_admin_list() {
        let list = " first@example.test, Second.Admin@Example.TEST ,";
        assert!(is_initial_admin(list, "first@example.test"));
        assert!(is_initial_admin(list, "second.admin@example.test"));
        assert!(!is_initial_admin(list, "someone@gmail.com"));
        assert!(!is_initial_admin(list, ""));
        assert!(!is_initial_admin("", "first@example.test"));
    }

    #[test]
    fn domain_normalization() {
        assert_eq!(normalize_domain(" @UMD.edu ").as_deref(), Some("umd.edu"));
        assert_eq!(normalize_domain("localhost"), None);
        assert_eq!(normalize_domain("a..b"), None);
        assert_eq!(normalize_domain("-a.com"), None);
    }

    fn me() -> Principal<'static> {
        Principal { user_id: "u1", email: "Me@umd.edu", org_id: Some("umd") }
    }

    fn grant(subject: Subject, role: Role) -> Grant {
        Grant { subject, role }
    }

    /// A single item owned by `owner` with `grants` and no folders above it.
    fn item(owner: &str, grants: Vec<Grant>) -> Vec<Level<'_>> {
        vec![Level { owner_id: owner, grants }]
    }

    #[test]
    fn shr_01_highest_role_wins() {
        let grants = vec![grant(Subject::Org("umd".into()), Role::Viewer), grant(Subject::User("u1".into()), Role::Editor)];
        assert_eq!(effective_role(&me(), &item("other", grants.clone())), Some(Role::Editor));
        assert_eq!(effective_role(&me(), &item("u1", grants)), Some(Role::Owner));
    }

    #[test]
    fn shr_01_folder_grants_apply_recursively() {
        // procedure → sub folder → top folder (shared with me as viewer, then editor on sub).
        let levels = [
            Level { owner_id: "other", grants: vec![] },
            Level { owner_id: "other", grants: vec![grant(Subject::User("u1".into()), Role::Editor)] },
            Level { owner_id: "other", grants: vec![grant(Subject::User("u1".into()), Role::Viewer)] },
        ];
        assert_eq!(chain_roles(&me(), &levels), [Some(Role::Editor), Some(Role::Editor), Some(Role::Viewer)]);
        // A grant only on the item doesn't reveal the folders above it (breadcrumb).
        let levels = [
            Level { owner_id: "other", grants: vec![grant(Subject::User("u1".into()), Role::Viewer)] },
            Level { owner_id: "other", grants: vec![] },
        ];
        assert_eq!(chain_roles(&me(), &levels), [Some(Role::Viewer), None]);
    }

    #[test]
    fn folder_owner_is_editor_of_contents_not_owner() {
        let levels = [Level { owner_id: "other", grants: vec![] }, Level { owner_id: "u1", grants: vec![] }];
        assert_eq!(chain_roles(&me(), &levels), [Some(Role::Editor), Some(Role::Owner)]);
    }

    #[test]
    fn shr_02_everyone_is_view_only() {
        let stranger = Principal { user_id: "x", email: "x@gmail.com", org_id: None };
        assert_eq!(effective_role(&stranger, &item("other", vec![grant(Subject::Everyone, Role::Editor)])), Some(Role::Viewer));
    }

    #[test]
    fn shr_02_org_grant_needs_membership() {
        let levels = item("other", vec![grant(Subject::Org("umd".into()), Role::Editor)]);
        let outsider = Principal { user_id: "x", email: "x@gmail.com", org_id: None };
        assert_eq!(effective_role(&outsider, &levels), None);
        assert_eq!(effective_role(&me(), &levels), Some(Role::Editor));
    }

    #[test]
    fn shr_03_pending_email_grant_matches_case_insensitively() {
        let levels = item("other", vec![grant(Subject::Email("me@UMD.EDU".into()), Role::Viewer)]);
        assert_eq!(effective_role(&me(), &levels), Some(Role::Viewer));
    }

    #[test]
    fn grants_cannot_create_owners() {
        assert_eq!(effective_role(&me(), &item("other", vec![grant(Subject::User("u1".into()), Role::Owner)])), Some(Role::Editor));
    }

    #[test]
    fn shr_05_no_grant_no_access() {
        assert_eq!(effective_role(&me(), &item("someone-else", vec![])), None);
        assert_eq!(effective_role(&me(), &[]), None);
    }

    #[test]
    fn subject_and_role_columns_round_trip() {
        assert_eq!(Subject::from_columns("org", "o1"), Some(Subject::Org("o1".into())));
        assert_eq!(Subject::from_columns("everyone", ""), Some(Subject::Everyone));
        assert_eq!(Subject::from_columns("admin", "x"), None);
        for r in [Role::Viewer, Role::Editor, Role::Owner] {
            assert_eq!(Role::parse(r.as_str()), Some(r));
        }
    }
}
