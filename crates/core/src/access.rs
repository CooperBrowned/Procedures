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

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Grant {
    pub subject: Subject,
    pub role: Role,
}

/// The requesting user, as the server knows them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Principal<'a> {
    pub user_id: &'a str,
    pub email: &'a str,
    pub org_id: Option<&'a str>,
}

/// SHR-01: effective role = highest role from any grant on the item or any ancestor folder.
/// `owner_ids` are the owners of the item and each ancestor folder. Admin status is
/// deliberately not an input (ORG-06).
pub fn effective_role<'g>(p: &Principal<'_>, owner_ids: &[&str], grants: impl IntoIterator<Item = &'g Grant>) -> Option<Role> {
    let mut best = owner_ids.contains(&p.user_id).then_some(Role::Owner);
    for g in grants {
        let applies = match &g.subject {
            Subject::User(id) => id == p.user_id,
            Subject::Email(e) => e.eq_ignore_ascii_case(p.email),
            Subject::Org(o) => p.org_id == Some(o.as_str()),
            Subject::Everyone => true,
        };
        if applies {
            let role = match g.subject {
                Subject::Everyone => Role::Viewer,
                // Ownership comes only from the owner column; a grant can't make an owner.
                _ => g.role.min(Role::Editor),
            };
            best = best.max(Some(role));
        }
    }
    best
}

/// The lowercased domain part of an email, or `None` if it isn't shaped like one.
pub fn email_domain(email: &str) -> Option<String> {
    let (local, domain) = email.rsplit_once('@')?;
    if local.is_empty() || domain.is_empty() || domain.starts_with('.') || domain.ends_with('.') || !domain.contains('.') {
        return None;
    }
    Some(domain.to_ascii_lowercase())
}

/// Normalise a domain an admin types for an org (ORG-01): lowercase, trimmed, no leading `@`.
pub fn normalise_domain(input: &str) -> Option<String> {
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

#[cfg(test)]
mod tests {
    use super::*;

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
    fn domain_normalisation() {
        assert_eq!(normalise_domain(" @UMD.edu ").as_deref(), Some("umd.edu"));
        assert_eq!(normalise_domain("localhost"), None);
        assert_eq!(normalise_domain("a..b"), None);
        assert_eq!(normalise_domain("-a.com"), None);
    }

    fn me() -> Principal<'static> {
        Principal { user_id: "u1", email: "Me@umd.edu", org_id: Some("umd") }
    }

    #[test]
    fn shr_01_highest_role_wins() {
        let grants = [
            Grant { subject: Subject::Org("umd".into()), role: Role::Viewer },
            Grant { subject: Subject::User("u1".into()), role: Role::Editor },
        ];
        assert_eq!(effective_role(&me(), &[], &grants), Some(Role::Editor));
        assert_eq!(effective_role(&me(), &["u1"], &grants), Some(Role::Owner));
    }

    #[test]
    fn shr_02_everyone_is_view_only() {
        let grants = [Grant { subject: Subject::Everyone, role: Role::Editor }];
        let stranger = Principal { user_id: "x", email: "x@gmail.com", org_id: None };
        assert_eq!(effective_role(&stranger, &[], &grants), Some(Role::Viewer));
    }

    #[test]
    fn shr_02_org_grant_needs_membership() {
        let grants = [Grant { subject: Subject::Org("umd".into()), role: Role::Editor }];
        let outsider = Principal { user_id: "x", email: "x@gmail.com", org_id: None };
        assert_eq!(effective_role(&outsider, &[], &grants), None);
        assert_eq!(effective_role(&me(), &[], &grants), Some(Role::Editor));
    }

    #[test]
    fn shr_03_pending_email_grant_matches_case_insensitively() {
        let grants = [Grant { subject: Subject::Email("me@UMD.EDU".into()), role: Role::Viewer }];
        assert_eq!(effective_role(&me(), &[], &grants), Some(Role::Viewer));
    }

    #[test]
    fn grants_cannot_create_owners() {
        let grants = [Grant { subject: Subject::User("u1".into()), role: Role::Owner }];
        assert_eq!(effective_role(&me(), &[], &grants), Some(Role::Editor));
    }

    #[test]
    fn shr_05_no_grant_no_access() {
        assert_eq!(effective_role(&me(), &["someone-else"], &[]), None);
    }
}
