//! BOM-09: how long one of a part would take to build if started today: its BOM expanded into
//! what's made (by which procedure, how many runs), bought (with its lead time) or already in
//! stock, scheduled forward from today. Worked out here, where the BOMs, stock and the record of
//! which procedures make which parts are.

use super::{fail, reply, WorkspaceRoom};
use crate::db::{all, d1, s};
use procedures_core::inv::bom::Key;
use procedures_core::inv::part::Part;
use procedures_core::inv::qty::Qty;
use procedures_core::inv::raw::Blank;
use procedures_core::inv::schedule::{
    date_of, day_number, expand, schedule_forward, Choice, Flag, Maker, Material, PlanInput, PlanPart, PlanRow, RowKind,
};
use procedures_core::revision::MakeSpec;
use serde::Deserialize;
use serde_json::json;
use std::collections::{BTreeMap, BTreeSet};
use worker::*;

fn plan_part(p: &Part) -> PlanPart {
    // PART-09: the preferred listing's lead time, else the first one that gives one.
    let listing =
        p.suppliers.iter().find(|l| l.preferred && l.lead_days.is_some()).or_else(|| p.suppliers.iter().find(|l| l.lead_days.is_some()));
    PlanPart {
        name: p.name.clone(),
        ipn: p.current_ipn().to_string(),
        source: p.source,
        lead_days: p.lead_days,
        buy_lead_days: listing.and_then(|l| l.lead_days),
        build_hours: p.build_hours,
    }
}

/// The plan's rows, and for each row no procedure makes, the procedures that make another
/// revision of its part (by row key).
type PlanOut = (Vec<PlanRow>, BTreeMap<String, Vec<serde_json::Value>>);

impl WorkspaceRoom {
    /// GET parts/{id}/revisions/{rev}/build-plan?qty=1&stock=1&today=YYYY-MM-DD — BOM-09.
    pub(super) async fn build_plan(&self, settings: &super::Settings, part_id: &str, rev_id: &str, url: &Url) -> Result<Response> {
        let q = |k: &str| url.query_pairs().find(|(n, _)| n == k).map(|(_, v)| v.to_string());
        let Some(qty) = Qty::parse(&q("qty").unwrap_or_else(|| "1".into())).filter(|q| q.is_positive()) else {
            return fail(400, "the quantity must be more than zero");
        };
        let use_stock = q("stock").as_deref() != Some("0");
        // The viewer's today, so "if started today" matches their calendar.
        let today = q("today").as_deref().and_then(day_number).unwrap_or_else(|| (Date::now().as_millis() / 86_400_000) as i64);
        let Some((root, _)) = self.load_part(part_id)? else { return fail(404, "no such part") };
        if root.revision(rev_id).is_none() {
            return fail(404, "no such revision");
        }
        let (mut rows, others) =
            match self.plan_rows(&settings.workspace_id, &root, Some(rev_id.to_string()), qty, use_stock, &BTreeMap::new()).await? {
                Ok(r) => r,
                Err(e) => return fail(400, e),
            };
        let done = schedule_forward(&mut rows, today);
        let hours =
            rows.iter().filter(|r| r.kind == RowKind::Make).filter_map(|r| r.hours).fold(Qty::ZERO, |a, h| a.checked_add(h).unwrap_or(a));
        let out: Vec<serde_json::Value> = rows
            .iter()
            .map(|r| {
                let mut v = serde_json::to_value(r).unwrap_or_default();
                if let Some(o) = v.as_object_mut() {
                    o.insert("start".into(), json!(date_of(r.start)));
                    o.insert("end".into(), json!(date_of(r.end)));
                    // MAKE-01: no procedure makes this revision, but these make another one.
                    if let Some(list) = others.get(&r.key) {
                        o.insert("other_makers".into(), json!(list));
                    }
                }
                v
            })
            .collect();
        reply(&json!({ "today": date_of(today), "done": date_of(done), "days": done - today, "hours": hours, "rows": out }), 200)
    }

    /// BOM-09 (and SCHED-02/03 when goals return): `qty` of the part revision expanded into rows.
    async fn plan_rows(
        &self,
        workspace_id: &str,
        root: &Part,
        rev: Option<String>,
        qty: Qty,
        use_stock: bool,
        choices: &BTreeMap<String, Choice>,
    ) -> Result<std::result::Result<PlanOut, String>> {
        let (mut cat, mut parts) = self.catalog_for(vec![root.clone()], &[])?;

        // MAKE-01: which locked procedure revisions make each designed part here.
        #[derive(Deserialize)]
        struct Ref {
            part_id: String,
            part_rev_id: Option<String>,
            revision_id: String,
        }
        let mut refs: Vec<Ref> = Vec::new();
        for id in parts.keys() {
            refs.extend(
                self.sql()
                    .exec(
                        "SELECT part_id, part_rev_id, revision_id FROM proc_refs WHERE part_id = ? AND role = 'output'",
                        vec![id.as_str().into()],
                    )?
                    .to_array::<Ref>()?,
            );
        }
        let rev_ids: BTreeSet<&str> = refs.iter().map(|r| r.revision_id.as_str()).collect();
        #[derive(Deserialize)]
        struct Rev {
            id: String,
            procedure_id: String,
            letter: String,
            letter_index: f64,
            content_json: Option<String>,
            title: String,
            code: Option<String>,
            locked_ms: Option<f64>,
        }
        let db = d1(&self.env).map_err(|e| Error::RustError(e.message))?;
        let revs: Vec<Rev> = if rev_ids.is_empty() {
            Vec::new()
        } else {
            all(
                &db,
                "SELECT r.id, r.procedure_id, r.letter, r.letter_index, r.content_json, p.title, p.code, r.locked_ms
                 FROM revisions r JOIN procedures p ON p.id = r.procedure_id
                 WHERE r.id IN (SELECT value FROM json_each(?1)) AND r.state = 'locked' AND r.inactive = 0 AND p.inactive = 0 AND p.workspace_id = ?2",
                &[s(&serde_json::to_string(&rev_ids)?), s(workspace_id)],
            )
            .await
            .map_err(|e| Error::RustError(e.message))?
        };
        // The newest locked revision of each procedure; then, per part, the procedure locked most
        // recently.
        let mut newest: BTreeMap<&str, &Rev> = BTreeMap::new();
        for r in &revs {
            if newest.get(r.procedure_id.as_str()).is_none_or(|n| r.letter_index > n.letter_index) {
                newest.insert(&r.procedure_id, r);
            }
        }
        let mut makers: BTreeMap<Key, (f64, Maker)> = BTreeMap::new();
        // Every part revision each procedure's newest locked revision makes.
        let mut outputs: Vec<(String, Option<String>, &Rev)> = Vec::new();
        let mut extra: Vec<String> = Vec::new();
        for r in newest.values() {
            let Some(spec) = r
                .content_json
                .as_deref()
                .and_then(|c| serde_json::from_str::<serde_json::Value>(c).ok())
                .and_then(|v| v.get("make").cloned())
                .and_then(|m| serde_json::from_value::<MakeSpec>(m).ok())
            else {
                continue;
            };
            let materials: Vec<Material> = spec
                .materials
                .iter()
                .filter_map(|l| {
                    Some(Material {
                        part_id: l.part_id.clone(),
                        revision_id: l.revision_id.clone(),
                        qty: Qty::parse(&l.qty)?,
                        blank: l.blank.clone(),
                    })
                })
                .collect();
            for out in &spec.outputs {
                let Some(per_run) = Qty::parse(&out.qty) else { continue };
                if !refs.iter().any(|x| x.revision_id == r.id && x.part_id == out.part_id && x.part_rev_id == out.revision_id) {
                    continue;
                }
                outputs.push((out.part_id.clone(), out.revision_id.clone(), r));
                let key: Key = (out.part_id.clone(), out.revision_id.clone());
                let when = r.locked_ms.unwrap_or(0.0);
                if makers.get(&key).is_some_and(|(w, _)| *w >= when) {
                    continue;
                }
                extra.extend(materials.iter().map(|m| m.part_id.clone()).filter(|id| !parts.contains_key(id)));
                makers.insert(
                    key,
                    (
                        when,
                        Maker {
                            procedure_id: r.procedure_id.clone(),
                            revision_id: r.id.clone(),
                            letter: r.letter.clone(),
                            title: r.title.clone(),
                            code: r.code.clone(),
                            per_run,
                            build_hours: spec.build_hours.as_deref().and_then(Qty::parse),
                            materials: materials.clone(),
                        },
                    ),
                );
            }
        }
        // Process materials may be parts the BOMs don't reach.
        if !extra.is_empty() {
            let (more, more_parts) = self.catalog_for(Vec::new(), &extra)?;
            cat.parts.extend(more.parts);
            cat.revisions.extend(more.revisions);
            parts.extend(more_parts);
        }
        let makers: BTreeMap<Key, Maker> = makers.into_iter().map(|(k, (_, m))| (k, m)).collect();
        let infos: BTreeMap<String, PlanPart> = parts.iter().map(|(id, p)| (id.clone(), plan_part(p))).collect();
        let users = self.paths_of([root])?;
        let avail = |part: &str, rev: Option<&str>, blank: Option<&Blank>| self.available_for(part, rev, blank, &users).unwrap_or_default();
        let input = PlanInput { cat: &cat, parts: &infos, makers: &makers, available: &avail, use_stock, choices };
        let mut rows = match expand(&input, &(root.id.clone(), rev.clone()), qty) {
            Ok(r) => r,
            Err(e) => return Ok(Err(e.to_string())),
        };
        // A designed part's number is its revision's.
        for row in &mut rows {
            if let (Some(p), Some(r)) = (parts.get(&row.part_id), &row.revision_id) {
                if let Some(rv) = p.revision(r) {
                    row.ipn = rv.ipn.clone();
                }
            }
        }
        // A part no procedure makes in this revision may have one that makes an earlier one
        // (a new part revision, its procedure not yet revised): name it, with the part revision.
        let mut others: BTreeMap<String, Vec<serde_json::Value>> = BTreeMap::new();
        for row in rows.iter().filter(|r| r.flags.contains(&Flag::NoProcedure)) {
            let mut seen = BTreeSet::new();
            for (pid, prev, r) in &outputs {
                if pid != &row.part_id || prev == &row.revision_id || !seen.insert((&r.procedure_id, prev)) {
                    continue;
                }
                let letter = |rev: &Option<String>| rev.as_deref().and_then(|x| parts.get(pid)?.revision(x)).map(|v| v.letter.clone());
                let (makes, wanted) = (letter(prev), letter(&row.revision_id));
                others.entry(row.key.clone()).or_default().push(json!({
                    "procedure_id": r.procedure_id, "letter": r.letter, "title": r.title, "code": r.code, "makes_letter": makes, "wanted_letter": wanted,
                }));
            }
        }
        Ok(Ok((rows, others)))
    }
}
