//! The location tree (STK-01): one root per workspace, at most 16 deep, renamed and moved
//! freely, made inactive only when empty, never deleted.

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use thiserror::Error;

pub const MAX_DEPTH: usize = 16;
pub const MAX_NAME: usize = 100;
pub const ROOT_ID: &str = "root";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Location {
    pub id: String,
    /// `None` only for the root.
    pub parent_id: Option<String>,
    pub name: String,
    #[serde(default)]
    pub inactive: bool,
    #[serde(default)]
    pub notes: String,
}

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum LocationError {
    #[error("location names are 1–{MAX_NAME} characters")]
    BadName,
    #[error("no such location")]
    Unknown,
    #[error("a location can't go inside itself or one of its own sub-locations")]
    Cycle,
    #[error("locations nest at most {MAX_DEPTH} deep")]
    TooDeep,
    #[error("the top location can't be moved or made inactive")]
    Root,
    #[error("only an empty location can be made inactive: move its stock and sub-locations out first")]
    NotEmpty,
    #[error("an inactive location can't take new stock or sub-locations")]
    Inactive,
}

pub fn check_name(name: &str) -> Result<String, LocationError> {
    let n = name.trim();
    if n.is_empty() || n.chars().count() > MAX_NAME {
        return Err(LocationError::BadName);
    }
    Ok(n.to_string())
}

/// Depth of `id` (root = 0), or an error on a dangling parent or a loop.
pub fn depth(tree: &BTreeMap<String, Location>, id: &str) -> Result<usize, LocationError> {
    let mut d = 0;
    let mut cur = tree.get(id).ok_or(LocationError::Unknown)?;
    let mut seen = BTreeSet::new();
    while let Some(p) = &cur.parent_id {
        if !seen.insert(cur.id.clone()) {
            return Err(LocationError::Cycle);
        }
        cur = tree.get(p).ok_or(LocationError::Unknown)?;
        d += 1;
    }
    Ok(d)
}

/// Height of the subtree under `id` (a leaf = 0).
fn height(tree: &BTreeMap<String, Location>, id: &str, guard: usize) -> usize {
    if guard > MAX_DEPTH + 1 {
        return guard;
    }
    tree.values().filter(|l| l.parent_id.as_deref() == Some(id)).map(|c| 1 + height(tree, &c.id, guard + 1)).max().unwrap_or(0)
}

/// May a new location go under `parent`?
pub fn check_add(tree: &BTreeMap<String, Location>, parent: &str) -> Result<(), LocationError> {
    let p = tree.get(parent).ok_or(LocationError::Unknown)?;
    if p.inactive {
        return Err(LocationError::Inactive);
    }
    if depth(tree, parent)? + 1 > MAX_DEPTH {
        return Err(LocationError::TooDeep);
    }
    Ok(())
}

/// May `id` move under `new_parent`?
pub fn check_move(tree: &BTreeMap<String, Location>, id: &str, new_parent: &str) -> Result<(), LocationError> {
    let l = tree.get(id).ok_or(LocationError::Unknown)?;
    if l.parent_id.is_none() {
        return Err(LocationError::Root);
    }
    let target = tree.get(new_parent).ok_or(LocationError::Unknown)?;
    if target.inactive {
        return Err(LocationError::Inactive);
    }
    // The new parent must not be `id` or under it.
    let mut cur = Some(new_parent.to_string());
    while let Some(c) = cur {
        if c == id {
            return Err(LocationError::Cycle);
        }
        cur = tree.get(&c).and_then(|x| x.parent_id.clone());
    }
    if depth(tree, new_parent)? + 1 + height(tree, id, 0) > MAX_DEPTH {
        return Err(LocationError::TooDeep);
    }
    Ok(())
}

/// Ids of `id` and everything under it.
pub fn subtree(tree: &BTreeMap<String, Location>, id: &str) -> Vec<String> {
    let mut out = vec![id.to_string()];
    let mut i = 0;
    while i < out.len() {
        let cur = out[i].clone();
        out.extend(tree.values().filter(|l| l.parent_id.as_deref() == Some(cur.as_str())).map(|l| l.id.clone()));
        i += 1;
        if out.len() > 100_000 {
            break;
        }
    }
    out
}

/// Names from the root down to `id`.
pub fn path(tree: &BTreeMap<String, Location>, id: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = tree.get(id);
    while let Some(l) = cur {
        out.push(l.name.clone());
        if out.len() > MAX_DEPTH + 1 {
            break;
        }
        cur = l.parent_id.as_ref().and_then(|p| tree.get(p));
    }
    out.reverse();
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tree(pairs: &[(&str, Option<&str>)]) -> BTreeMap<String, Location> {
        pairs
            .iter()
            .map(|(id, p)| {
                (
                    id.to_string(),
                    Location {
                        id: id.to_string(),
                        parent_id: p.map(Into::into),
                        name: id.to_string(),
                        inactive: false,
                        notes: String::new(),
                    },
                )
            })
            .collect()
    }

    #[test]
    fn stk_01_moves_depth_and_cycles() {
        let t = tree(&[("root", None), ("shop", Some("root")), ("shelf", Some("shop")), ("bin", Some("shelf")), ("lab", Some("root"))]);
        assert!(check_move(&t, "shelf", "lab").is_ok());
        assert_eq!(check_move(&t, "shop", "bin"), Err(LocationError::Cycle));
        assert_eq!(check_move(&t, "shop", "shop"), Err(LocationError::Cycle));
        assert_eq!(check_move(&t, "root", "lab"), Err(LocationError::Root));
        assert_eq!(path(&t, "bin"), vec!["root", "shop", "shelf", "bin"]);
        assert_eq!(subtree(&t, "shop").len(), 3);
        // A chain 16 deep is the limit.
        let mut pairs: Vec<(String, Option<String>)> = vec![("root".into(), None)];
        for i in 1..=16 {
            pairs.push((format!("l{i}"), Some(if i == 1 { "root".into() } else { format!("l{}", i - 1) })));
        }
        let deep: BTreeMap<String, Location> = pairs
            .iter()
            .map(|(id, p)| {
                (id.clone(), Location { id: id.clone(), parent_id: p.clone(), name: id.clone(), inactive: false, notes: String::new() })
            })
            .collect();
        assert_eq!(depth(&deep, "l16"), Ok(16));
        assert_eq!(check_add(&deep, "l16"), Err(LocationError::TooDeep));
        assert!(check_add(&deep, "l15").is_ok());
        // Moving a 2-high subtree under l15 would reach 18.
        let mut t2 = deep.clone();
        t2.insert(
            "a".into(),
            Location { id: "a".into(), parent_id: Some("root".into()), name: "a".into(), inactive: false, notes: String::new() },
        );
        t2.insert(
            "b".into(),
            Location { id: "b".into(), parent_id: Some("a".into()), name: "b".into(), inactive: false, notes: String::new() },
        );
        assert_eq!(check_move(&t2, "a", "l15"), Err(LocationError::TooDeep));
        assert!(check_move(&t2, "a", "l14").is_ok());
        assert_eq!(check_name("  "), Err(LocationError::BadName));
    }
}
