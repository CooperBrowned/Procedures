//! §28 Traceability, import and export in the Workspace DO: genealogy (TRC-02), reverse trace
//! (TRC-03), CSV exports (TRC-05), CSV import (TRC-06) and part bundles (TRC-07).

use super::{fail, id, now, part_fail, reply, summary, Caller, Settings, WorkspaceRoom};
use procedures_core::inv::bundle::{self, Bundle, BundleLine, BundlePart};
use procedures_core::inv::csv;
use procedures_core::inv::import::{self, RowIn, MAX_ROWS};
use procedures_core::inv::ipn::{Kind, YearTree};
use procedures_core::inv::ledger::LedgerBody;
use procedures_core::inv::location::{self, Location};
use procedures_core::inv::part::{create, ImportedFrom, NewPart, Part, SupplierListing};
use procedures_core::inv::qty::Qty;
use procedures_core::inv::stock::{StockItem, Tracking};
use procedures_core::inv::units::{to_canonical, Factors};
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use worker::*;

/// How far a genealogy or trace follows links, and how many items it shows.
const MAX_DEPTH: usize = 16;
const MAX_NODES: usize = 500;

#[derive(Deserialize)]
struct UseRow {
    item_id: String,
    run_id: Option<String>,
    before_q: Option<String>,
    after_q: String,
}

#[derive(Deserialize)]
struct Json {
    json: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ImportBody {
    rows: Vec<RowIn>,
    #[serde(default)]
    apply: bool,
    /// Spreadsheet category values → category ids (TRC-06: categories mapped to the tree).
    #[serde(default)]
    categories: BTreeMap<String, String>,
    /// Used for rows with no category / no location.
    #[serde(default)]
    category_id: Option<String>,
    #[serde(default)]
    location_id: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct BundleBody {
    bundle: Bundle,
    #[serde(default)]
    apply: bool,
    /// Source part id → category id here.
    #[serde(default)]
    categories: BTreeMap<String, String>,
}

/// Where each import row's part comes from.
enum Target {
    Existing(Box<Part>),
    /// The index of the row that makes it (an earlier row, or this one).
    New(usize),
}

fn used(r: &UseRow) -> Qty {
    let before = r.before_q.as_deref().and_then(Qty::parse).unwrap_or_default();
    let after = Qty::parse(&r.after_q).unwrap_or_default();
    before.checked_sub(after).unwrap_or_default()
}

/// TRC-02: a part a run used up went into the items it made whose BOM lists it, or into all of
/// them when none does (a process material, or a run without BOMs).
fn went_into(kids: &[(String, BTreeSet<String>)], made: &str, part: &str) -> bool {
    !kids.iter().any(|(_, k)| k.contains(part)) || kids.iter().any(|(id, k)| id == made && k.contains(part))
}

pub(super) fn ops_has(op: &str) -> String {
    format!("(',' || ops || ',') LIKE '%,{op},%'")
}

impl WorkspaceRoom {
    pub(super) async fn exchange_route(
        &self,
        req: &mut Request,
        settings: &Settings,
        caller: &Caller,
        segs: &[&str],
        url: &Url,
    ) -> Result<Option<Response>> {
        let query = |k: &str| url.query_pairs().find(|(a, _)| a == k).map(|(_, v)| v.into_owned());
        let r = match (req.method(), segs) {
            (Method::Get, ["stock", iid, "genealogy"]) => {
                let Some(it) = self.load_item(iid)? else { return Ok(Some(fail(404, "no such stock item")?)) };
                let locs = self.locations()?;
                let mut parts = BTreeMap::new();
                let mut seen = BTreeSet::new();
                reply(&self.genealogy(&it, 0, &mut seen, &locs, &mut parts)?, 200)
            }
            (Method::Get, ["stock", iid, "trace"]) => {
                let Some(it) = self.load_item(iid)? else { return Ok(Some(fail(404, "no such stock item")?)) };
                // A lot is every item carrying its number, wherever splits sent them.
                let roots = match &it.lot {
                    Some(lot) => {
                        self.items_where("part_id = ? AND lot = ?", vec![it.part_id.as_str().into(), lot.as_str().into()], 1_000)?
                    }
                    None => vec![it.clone()],
                };
                let locs = self.locations()?;
                let mut parts = BTreeMap::new();
                let mut seen = BTreeSet::new();
                let mut nodes = Vec::new();
                for r in &roots {
                    nodes.push(self.trace(r, 0, &mut seen, &locs, &mut parts)?);
                }
                reply(&json!({ "lot": it.lot, "roots": nodes, "truncated": seen.len() >= MAX_NODES }), 200)
            }
            (Method::Get, ["stock.csv"]) => self.stock_csv(query("location").as_deref(), query("status").as_deref(), query("q").as_deref()),
            (Method::Get, ["parts", pid, "bundle"]) => {
                let tree = query("tree").as_deref() == Some("1");
                match self.export_bundle(settings, pid, tree)? {
                    Ok(b) => reply(&b, 200),
                    Err((s, m)) => fail(s, m),
                }
            }
            (Method::Post, ["import"]) => {
                let b: ImportBody = match req.json().await {
                    Ok(b) => b,
                    Err(e) => return Ok(Some(fail(400, format!("bad import: {e}"))?)),
                };
                self.import(settings, caller, b).await
            }
            (Method::Post, ["bundle"]) => {
                let b: BundleBody = match req.json().await {
                    Ok(b) => b,
                    Err(e) => return Ok(Some(fail(400, format!("that file isn't a part bundle this app can read: {e}"))?)),
                };
                self.import_bundle(settings, caller, b).await
            }
            _ => return Ok(None),
        };
        Ok(Some(r?))
    }

    // ---- TRC-02 / TRC-03 -------------------------------------------------------------------

    fn uses_where(&self, clause: &str, arg: &str) -> Result<Vec<UseRow>> {
        self.sql()
            .exec(
                &format!("SELECT item_id, run_id, before_q, after_q FROM stock_hist WHERE {clause} AND {} ORDER BY seq", ops_has("use_up")),
                vec![arg.into()],
            )?
            .to_array()
    }

    fn batches_of_run(&self, run: &str) -> Result<Vec<Value>> {
        let rows: Vec<Json> = self.sql().exec("SELECT json FROM batches WHERE run_id = ?", vec![run.into()])?.to_array()?;
        let mut out = Vec::new();
        for r in rows {
            let mut v: Value = serde_json::from_str(&r.json)?;
            let name = v["part_id"].as_str().and_then(|p| self.load_part(p).ok().flatten()).map(|(p, _)| p.name);
            v["part_name"] = json!(name);
            out.push(v);
        }
        Ok(out)
    }

    /// TRC-02: each item a run made, with the parts its revision's BOM lists.
    fn made_bom_children(&self, run: &str) -> Result<Vec<(String, BTreeSet<String>)>> {
        #[derive(Deserialize)]
        struct Made {
            item_id: String,
        }
        let made: Vec<Made> = self
            .sql()
            .exec(&format!("SELECT DISTINCT item_id FROM stock_hist WHERE run_id = ? AND {}", ops_has("add")), vec![run.into()])?
            .to_array()?;
        let mut out = Vec::new();
        for m in made {
            let Some(it) = self.load_item(&m.item_id)? else { continue };
            let kids = match (self.load_part(&it.part_id)?, it.revision_id.as_deref()) {
                (Some((p, _)), Some(r)) => {
                    p.revision(r).map(|r| r.bom.iter().map(|l| l.child_part_id.clone()).collect()).unwrap_or_default()
                }
                _ => BTreeSet::new(),
            };
            out.push((it.id, kids));
        }
        Ok(out)
    }

    /// TRC-02: what's installed in an item, what its run used up to make it, and that run.
    fn genealogy(
        &self,
        it: &StockItem,
        depth: usize,
        seen: &mut BTreeSet<String>,
        locs: &BTreeMap<String, Location>,
        parts: &mut BTreeMap<String, Option<(Part, u64)>>,
    ) -> Result<Value> {
        seen.insert(it.id.clone());
        let mut v = self.item_view(it, locs, parts)?;
        let deeper = depth < MAX_DEPTH && seen.len() < MAX_NODES;
        let mut consumed = Vec::new();
        let mut batches = Vec::new();
        if let Some(run) = &it.made_by_run {
            let kids = self.made_bom_children(run)?;
            for u in self.uses_where("run_id = ?", run)? {
                let Some(c) = self.load_item(&u.item_id)? else { continue };
                if !went_into(&kids, &it.id, &c.part_id) {
                    continue;
                }
                let node = if deeper && !seen.contains(&c.id) {
                    self.genealogy(&c, depth + 1, seen, locs, parts)?
                } else {
                    self.item_view(&c, locs, parts)?
                };
                consumed.push(json!({ "qty": used(&u).to_string(), "node": node }));
            }
            batches = self.batches_of_run(run)?;
        }
        let mut installed = Vec::new();
        for c in self.items_where("installed_in = ?", vec![it.id.as_str().into()], 500)? {
            installed.push(if deeper && !seen.contains(&c.id) {
                self.genealogy(&c, depth + 1, seen, locs, parts)?
            } else {
                self.item_view(&c, locs, parts)?
            });
        }
        v["run_id"] = json!(it.made_by_run);
        v["consumed"] = json!(consumed);
        v["batches"] = json!(batches);
        v["installed"] = json!(installed);
        Ok(v)
    }

    /// TRC-03: every run an item was used in, what those runs made, and onward, plus whatever
    /// it's installed in.
    fn trace(
        &self,
        it: &StockItem,
        depth: usize,
        seen: &mut BTreeSet<String>,
        locs: &BTreeMap<String, Location>,
        parts: &mut BTreeMap<String, Option<(Part, u64)>>,
    ) -> Result<Value> {
        seen.insert(it.id.clone());
        let mut v = self.item_view(it, locs, parts)?;
        let deeper = depth < MAX_DEPTH && seen.len() < MAX_NODES;
        let mut runs: Vec<(String, Qty)> = Vec::new();
        for u in self.uses_where("item_id = ?", &it.id)? {
            let Some(run) = u.run_id.clone() else { continue };
            let q = used(&u);
            match runs.iter_mut().find(|(r, _)| *r == run) {
                Some((_, t)) => *t = t.checked_add(q).unwrap_or(*t),
                None => runs.push((run, q)),
            }
        }
        let mut used_in = Vec::new();
        for (run, qty) in runs {
            #[derive(Deserialize)]
            struct Made {
                item_id: String,
            }
            let made: Vec<Made> = self
                .sql()
                .exec(
                    &format!("SELECT DISTINCT item_id FROM stock_hist WHERE run_id = ? AND {}", ops_has("add")),
                    vec![run.as_str().into()],
                )?
                .to_array()?;
            let kids = self.made_bom_children(&run)?;
            let mut nodes = Vec::new();
            for m in made {
                if seen.contains(&m.item_id) || !went_into(&kids, &m.item_id, &it.part_id) {
                    continue;
                }
                let Some(c) = self.load_item(&m.item_id)? else { continue };
                nodes.push(if deeper { self.trace(&c, depth + 1, seen, locs, parts)? } else { self.item_view(&c, locs, parts)? });
            }
            used_in.push(json!({ "run_id": run, "qty": qty.to_string(), "batches": self.batches_of_run(&run)?, "made": nodes }));
        }
        v["used_in"] = json!(used_in);
        v["installed_in"] = match &it.installed_in {
            Some(p) if !seen.contains(p) && deeper => match self.load_item(p)? {
                Some(parent) => self.trace(&parent, depth + 1, seen, locs, parts)?,
                None => Value::Null,
            },
            _ => Value::Null,
        };
        Ok(v)
    }

    // ---- TRC-05 ----------------------------------------------------------------------------

    /// Category names, top first, for a part's category in its year's tree.
    fn category_names(&self, trees: &mut BTreeMap<u8, Option<YearTree>>, year: u8, cat: &str) -> Result<Vec<String>> {
        if let std::collections::btree_map::Entry::Vacant(e) = trees.entry(year) {
            e.insert(self.tree(year)?.map(|(t, _)| t));
        }
        Ok(trees[&year].as_ref().and_then(|t| t.path(cat)).map(|p| p.iter().map(|c| c.name.clone()).collect()).unwrap_or_default())
    }

    /// TRC-05: the parts list as CSV, with the same filters as the list, and one column per
    /// parameter.
    pub(super) fn parts_csv(&self, list: Vec<(Part, u64)>) -> Result<Response> {
        #[derive(Deserialize)]
        struct OnHand {
            part_id: String,
            q: i64,
        }
        let on_hand: BTreeMap<String, i64> = self
            .sql()
            .exec("SELECT part_id, SUM(qty) AS q FROM items WHERE status = 'ok' AND location_id IS NOT NULL GROUP BY part_id", None)?
            .to_array::<OnHand>()?
            .into_iter()
            .map(|r| (r.part_id, r.q))
            .collect();
        let params_of = |p: &Part| match p.kind {
            Kind::Designed => p.latest_locked().or(p.revisions.last()).map(|r| r.parameters.clone()).unwrap_or_default(),
            Kind::Catalogue | Kind::Raw => p.parameters.clone(),
        };
        let mut names: Vec<String> = Vec::new();
        for (p, _) in &list {
            for x in params_of(p) {
                if !names.contains(&x.name) {
                    names.push(x.name);
                }
            }
        }
        let mut head: Vec<String> = [
            "IPN",
            "Name",
            "Kind",
            "Revision",
            "Category",
            "Unit",
            "Tracking",
            "Manufacturer",
            "MPN",
            "Description",
            "Suppliers",
            "Unit price (USD)",
            "On hand",
            "Obsolete",
        ]
        .iter()
        .map(|s| s.to_string())
        .collect();
        head.extend(names.iter().cloned());
        let mut out = csv::row(&head);
        let mut trees = BTreeMap::new();
        for (p, updated) in &list {
            let s = summary(p, *updated);
            let rev = p.latest_locked().or(p.revisions.last());
            let unit = s.form.canonical_unit();
            let params = params_of(p);
            let mut cells = vec![
                s.ipn.clone(),
                p.name.clone(),
                match p.kind {
                    Kind::Designed if p.is_mix => "recipe".into(),
                    Kind::Designed => "designed".into(),
                    Kind::Catalogue => "catalog".into(),
                    Kind::Raw => "raw".into(),
                },
                rev.map(|r| r.letter.clone()).unwrap_or_default(),
                self.category_names(&mut trees, s.year, &s.category_id)?.join(" › "),
                unit.to_string(),
                serde_json::to_value(p.tracking)?.as_str().unwrap_or_default().to_string(),
                p.manufacturer.clone(),
                p.mpn.clone(),
                rev.map_or(p.description.clone(), |r| r.description.clone()),
                p.suppliers
                    .iter()
                    .map(|l| if l.sku.is_empty() { l.supplier.clone() } else { format!("{} {}", l.supplier, l.sku) })
                    .collect::<Vec<_>>()
                    .join("; "),
                s.price.map(|q| q.to_string()).unwrap_or_default(),
                Qty::from_micro(on_hand.get(&p.id).copied().unwrap_or(0) as i128).to_string(),
                if p.obsolete { "yes".into() } else { String::new() },
            ];
            for n in &names {
                cells.push(
                    params
                        .iter()
                        .find(|x| &x.name == n)
                        .map(|x| match &x.unit {
                            Some(u) if !u.is_empty() => format!("{} {u}", x.value),
                            _ => x.value.clone(),
                        })
                        .unwrap_or_default(),
                );
            }
            out += &csv::row(&cells);
        }
        csv_response(out, "parts.csv")
    }

    /// TRC-05: stock on hand, with value, optionally under one location.
    /// TRC-05: stock on hand as CSV, with the Stock tab's filters: location (and inside it),
    /// status, and the search box.
    fn stock_csv(&self, under: Option<&str>, status: Option<&str>, q: Option<&str>) -> Result<Response> {
        let locs = self.locations()?;
        let inside = |l: &str| match under {
            None => true,
            Some(u) => {
                let mut cur = Some(l.to_string());
                let mut n = 0;
                while let Some(c) = cur {
                    if c == u {
                        return true;
                    }
                    cur = locs.get(&c).and_then(|x| x.parent_id.clone());
                    n += 1;
                    if n > 20 {
                        break;
                    }
                }
                false
            }
        };
        let mut clause = String::from("location_id IS NOT NULL");
        let mut args: Vec<SqlStorageValue> = Vec::new();
        match status.filter(|s| !s.is_empty()) {
            Some(s) => {
                clause += " AND status = ?";
                args.push(s.into());
            }
            None => clause += " AND status IN ('ok', 'damaged')",
        }
        if let Some(q) = q.map(str::trim).filter(|q| !q.is_empty()) {
            let like = format!("%{}%", q.to_lowercase().replace('\\', "\\\\").replace('%', "\\%").replace('_', "\\_"));
            clause += " AND (lower(coalesce(serial, '')) LIKE ? ESCAPE '\\' OR lower(coalesce(lot, '')) LIKE ? ESCAPE '\\'
                         OR part_id IN (SELECT id FROM parts WHERE search LIKE ? ESCAPE '\\'))";
            args.extend([like.clone().into(), like.clone().into(), like.into()]);
        }
        let items = self.items_where(&clause, args, 60_000)?;
        let mut parts: BTreeMap<String, Option<(Part, u64)>> = BTreeMap::new();
        let mut out = csv::row(
            &[
                "IPN",
                "Part",
                "Revision",
                "Serial",
                "Lot",
                "Quantity",
                "Unit",
                "Location",
                "Status",
                "Expiry",
                "Supplier",
                "Unit price (USD)",
                "Value (USD)",
            ]
            .map(String::from),
        );
        let mut rows: Vec<(String, Vec<String>)> = Vec::new();
        for it in items.iter().filter(|i| i.location_id.as_deref().is_some_and(inside)) {
            if !parts.contains_key(&it.part_id) {
                parts.insert(it.part_id.clone(), self.load_part(&it.part_id)?);
            }
            let Some((p, _)) = parts[&it.part_id].as_ref() else { continue };
            let rev = it.revision_id.as_deref().and_then(|r| p.revision(r));
            let ipn = rev.map_or_else(|| p.current_ipn().to_string(), |r| r.ipn.clone());
            // STK-08: no price paid: valued at its estimated price.
            let value = p.price_of(it).and_then(|(u, _)| u.as_ratio().checked_mul(it.qty.as_ratio())).and_then(|r| r.to_qty());
            let cells = vec![
                ipn.clone(),
                p.name.clone(),
                rev.map(|r| r.letter.clone()).unwrap_or_default(),
                it.serial.clone().unwrap_or_default(),
                it.lot.clone().unwrap_or_default(),
                it.qty.to_string(),
                p.effective_form().0.canonical_unit().to_string(),
                it.location_id.as_deref().map(|l| location::path(&locs, l).join(" › ")).unwrap_or_default(),
                serde_json::to_value(it.status)?.as_str().unwrap_or_default().to_string(),
                it.expiry.clone().unwrap_or_default(),
                it.supplier.clone().unwrap_or_default(),
                it.unit_price.map(|q| q.to_string()).unwrap_or_default(),
                value.map(|q| q.to_string()).unwrap_or_default(),
            ];
            rows.push((format!("{ipn}\u{0}{}\u{0}{}", cells[3], cells[4]), cells));
        }
        rows.sort();
        for (_, c) in rows {
            out += &csv::row(&c);
        }
        csv_response(out, "stock-on-hand.csv")
    }

    // ---- TRC-06 ----------------------------------------------------------------------------

    fn part_by_ipn(&self, ipn: &str) -> Result<Option<Part>> {
        #[derive(Deserialize)]
        struct R {
            part_id: String,
        }
        let rows: Vec<R> = self.sql().exec("SELECT part_id FROM ipns WHERE ipn = ? COLLATE NOCASE", vec![ipn.into()])?.to_array()?;
        Ok(match rows.first() {
            Some(r) => self.load_part(&r.part_id)?.map(|(p, _)| p),
            None => None,
        })
    }

    fn live_parts(&self) -> Result<Vec<Part>> {
        let rows: Vec<Json> = self.sql().exec("SELECT json FROM parts WHERE void = 0", None)?.to_array()?;
        rows.iter().map(|r| serde_json::from_str(&r.json).map_err(Error::from)).collect()
    }

    /// A category of this year's tree by a mapped value, its name, or its code path.
    fn find_category(tree: &YearTree, map: &BTreeMap<String, String>, v: &str) -> Option<String> {
        if let Some(id) = map.get(v).or_else(|| map.get(v.trim())) {
            return Some(id.clone());
        }
        let v = v.trim().to_lowercase();
        if v.is_empty() {
            return None;
        }
        let squash = |s: &str| s.chars().filter(|c| c.is_alphanumeric()).collect::<String>().to_lowercase();
        tree.categories
            .iter()
            .filter(|c| tree.is_leaf(&c.id))
            .find(|c| {
                let path = tree.path(&c.id).unwrap_or_default();
                c.name.to_lowercase() == v
                    || path.iter().map(|x| x.name.to_lowercase()).collect::<Vec<_>>().join(" › ") == v
                    || path.iter().map(|x| x.name.to_lowercase()).collect::<Vec<_>>().join("/") == v
                    || squash(&path.iter().map(|x| x.code.clone()).collect::<String>()) == squash(&v)
            })
            .map(|c| c.id.clone())
    }

    async fn import(&self, settings: &Settings, caller: &Caller, b: ImportBody) -> Result<Response> {
        if b.rows.is_empty() || b.rows.len() > MAX_ROWS {
            return fail(400, format!("an import has 1–{MAX_ROWS} rows"));
        }
        let tree = self.current_tree(settings)?;
        let locs = self.locations()?;
        let existing = self.live_parts()?;
        // INV-04: looked up once, not per row (10,000 parts × 5,000 rows).
        let mut by_mpn: BTreeMap<String, &Part> = BTreeMap::new();
        let mut by_name: BTreeMap<String, &Part> = BTreeMap::new();
        for p in &existing {
            if p.kind == Kind::Catalogue && !p.mpn.trim().is_empty() {
                by_mpn.entry(p.mpn.trim().to_lowercase()).or_insert(p);
            }
            by_name.entry(p.name.to_lowercase()).or_insert(p);
        }
        let default_loc = match &b.location_id {
            Some(l) => match locs.get(l) {
                Some(x) if !x.inactive => Some(x.id.clone()),
                _ => return fail(400, "that default location doesn't exist"),
            },
            None => None,
        };
        let default_cat = match &b.category_id {
            Some(c) if tree.get(c).is_some() && tree.is_leaf(c) => Some(c.clone()),
            Some(_) => return fail(400, "the default category isn't a category of this year's tree with nothing under it"),
            None => None,
        };
        let mut errors: Vec<Value> = Vec::new();
        let mut plan: Vec<Value> = Vec::new();
        // Per row: the checked row, where its part comes from, its category and location.
        let mut work: Vec<(import::Row, Target, Option<String>, Option<String>)> = Vec::new();
        // Parts this file makes, by MPN or name, so later rows add to them (InvenTree stock rows).
        let mut made: BTreeMap<String, usize> = BTreeMap::new();
        for (i, raw) in b.rows.iter().enumerate() {
            let n = i + 2; // Row 1 is the header.
            let mut err = |m: String| errors.push(json!({ "row": n, "error": m }));
            let row = match import::check(raw) {
                Ok(r) => r,
                Err(e) => {
                    err(e);
                    continue;
                }
            };
            let mpn = raw.mpn.trim();
            let key = if mpn.is_empty() { format!("name:{}", row.name.to_lowercase()) } else { format!("mpn:{}", mpn.to_lowercase()) };
            let former = raw.former_ipn.trim();
            if former.chars().count() > procedures_core::inv::part::MAX_FORMER_IPN_CHARS {
                err("the old part number is longer than 64 characters".into());
                continue;
            }
            let target = if !raw.ipn.trim().is_empty() {
                match self.part_by_ipn(raw.ipn.trim())? {
                    Some(p) if p.void.is_none() => Target::Existing(Box::new(p)),
                    _ => {
                        err(format!("no part has the number {}", raw.ipn.trim()));
                        continue;
                    }
                }
            } else if let Some(p) = if former.is_empty() { None } else { self.part_by_ipn(former)?.filter(|p| p.void.is_none()) } {
                Target::Existing(Box::new(p))
            } else if let Some(p) = if mpn.is_empty() { by_name.get(&row.name.to_lowercase()) } else { by_mpn.get(&mpn.to_lowercase()) } {
                Target::Existing(Box::new((*p).clone()))
            } else if let Some(&first) = made.get(&key) {
                Target::New(first)
            } else {
                made.insert(key, i);
                Target::New(i)
            };
            // A new part needs a category.
            let category = match &target {
                Target::New(f) if *f == i => match if raw.category.trim().is_empty() {
                    default_cat.clone()
                } else {
                    Self::find_category(&tree, &b.categories, &raw.category)
                } {
                    Some(c) if tree.is_leaf(&c) => Some(c),
                    _ => {
                        err(if raw.category.trim().is_empty() {
                            "choose a category for it (or a default category)".into()
                        } else {
                            format!("choose a category for \"{}\"", raw.category.trim())
                        });
                        continue;
                    }
                },
                _ => None,
            };
            // Opening stock needs a location, and a quantity in a unit the part takes.
            let location = match row.qty {
                None => None,
                Some(_) => match (row.location.is_empty(), import::find_location(&locs, &row.location), &default_loc) {
                    (false, Some(l), _) => Some(l.id.clone()),
                    (false, None, _) => {
                        err(format!("no location \"{}\"", raw.location.trim()));
                        continue;
                    }
                    (true, _, Some(d)) => Some(d.clone()),
                    (true, _, None) => {
                        err("give a location for its stock (or a default location)".into());
                        continue;
                    }
                },
            };
            let (form, factors, tracking, name) = match &target {
                Target::Existing(p) => {
                    if p.is_mix && row.qty.is_some() {
                        err(format!("{} is a recipe, which is never stocked", p.name));
                        continue;
                    }
                    if p.kind == Kind::Designed && row.qty.is_some() && p.latest_locked().is_none() {
                        err(format!("{} has no locked revision, so it can't hold stock yet", p.name));
                        continue;
                    }
                    // RAW-12/13: a material's stock is filed where its stock goes by default.
                    if p.kind == Kind::Raw && row.qty.is_some() && (p.shape.is_some() || p.piece_category.is_none()) {
                        err(format!("{} is raw material: add its stock in the app, where it's filed (and sized)", p.name));
                        continue;
                    }
                    let (f, x) = p.effective_form();
                    (f, x.clone(), p.tracking, p.name.clone())
                }
                Target::New(f) => {
                    let first = if *f == i { &row } else { &work[*f].0 };
                    (first.form, Factors::default(), first.tracking, first.name.clone())
                }
            };
            if let Some(q) = row.qty {
                let unit = if raw.unit.trim().is_empty() { form.canonical_unit().to_string() } else { row.unit.clone() };
                match to_canonical(form, &factors, &q.to_string(), &unit) {
                    Ok(c) if tracking == Tracking::Serial && !c.is_whole() => {
                        err(format!("{name} is serial-tracked, so it's stocked in whole units"));
                        continue;
                    }
                    Ok(_) => {}
                    Err(e) => {
                        err(format!("{name}: {e}"));
                        continue;
                    }
                }
            }
            plan.push(json!({
                "row": n,
                "part": match &target {
                    Target::Existing(p) => json!({ "id": p.id, "ipn": p.current_ipn(), "name": p.name, "existing": true }),
                    Target::New(_) => json!({ "name": name, "existing": false, "category_id": category }),
                },
                "qty": row.qty.map(|q| q.to_string()),
                "unit": row.unit,
                "location": location.as_deref().map(|l| location::path(&locs, l).join(" › ")),
            }));
            work.push((row, target, category, location));
        }
        if !errors.is_empty() || !b.apply {
            let status = if errors.is_empty() { 200 } else { 422 };
            return reply(&json!({ "ok": errors.is_empty(), "errors": errors, "rows": plan }), status);
        }

        // Everything checked: make the parts, then add the stock.
        let mut next = settings.clone();
        let mut ids: BTreeMap<usize, String> = BTreeMap::new();
        let mut created = Vec::new();
        let t = now();
        for (i, (row, target, category, _)) in work.iter().enumerate() {
            let (Target::New(f), Some(cat)) = (target, category) else { continue };
            if *f != i {
                continue;
            }
            let raw = &b.rows[i];
            let new = NewPart {
                kind: row.kind,
                name: row.name.chars().take(200).collect(),
                category_id: cat.clone(),
                form: row.form,
                factors: Factors::default(),
                tracking: row.tracking,
                is_mix: row.is_mix,
                source: None,
                description: raw.description.trim().to_string(),
                manufacturer: raw.manufacturer.trim().to_string(),
                mpn: raw.mpn.trim().to_string(),
                copied_from: None,
                parameters: vec![],
                shape: None,
                tare: None,
            };
            let (mut part, n) = match create(&next.scheme, &tree, next.next_number, new, id()?, id()?) {
                Ok(x) => x,
                Err(e) => return part_fail(e),
            };
            next.next_number = n;
            part.notes = raw.notes.trim().chars().take(10_000).collect();
            let former = raw.former_ipn.trim();
            if !former.is_empty() {
                let revision_id = part.revisions.first().map(|r| r.id.clone());
                part.former_ipns = part
                    .check_former_ipns(vec![procedures_core::inv::part::FormerIpn { ipn: former.to_string(), revision_id }])
                    .unwrap_or_default();
            }
            if !raw.supplier.trim().is_empty() {
                part.suppliers.push(listing(id()?, raw.supplier.trim(), raw.sku.trim(), raw.url.trim(), part.form.canonical_unit())?);
            }
            self.save_settings(&next)?;
            let sum = self.save_part(&part, t)?;
            self.append(
                &next,
                &caller.user_id,
                t,
                LedgerBody::PartCreated { part_id: part.id.clone(), ipn: sum.ipn.clone(), snapshot: json!(part) },
            )?;
            ids.insert(i, part.id.clone());
            created.push((part.id.clone(), sum.ipn.clone()));
        }
        let mut stocked = 0;
        for (i, (row, target, _, location)) in work.iter().enumerate() {
            let (Some(q), Some(loc)) = (row.qty, location) else { continue };
            let part_id = match target {
                Target::Existing(p) => p.id.clone(),
                Target::New(f) => ids[f].clone(),
            };
            let raw = &b.rows[i];
            let body = super::stock::AddBody::import(
                part_id,
                q.to_string(),
                if raw.unit.trim().is_empty() { String::new() } else { row.unit.clone() },
                row.total_paid.map(|p| p.to_string()),
                Some(raw.supplier.trim().to_string()).filter(|s| !s.is_empty()),
                Some(raw.supplier_lot.trim().to_string()).filter(|s| !s.is_empty()),
                Some(raw.expiry.trim().to_string()).filter(|s| !s.is_empty()),
                loc.clone(),
            );
            let resp = self.add_stock(&next, caller, body)?;
            if resp.status_code() >= 300 {
                // Checked above, so this is a bug or a race; say which row.
                return fail(500, format!("row {}: the stock couldn't be added after checking; the parts before it were made", i + 2));
            }
            stocked += 1;
        }
        self.broadcast(&json!({ "type": "parts" }).to_string());
        for (pid, ipn) in &created {
            self.audit(&caller.user_id, "part.created", pid, json!({ "ipn": ipn, "from": "import" })).await;
        }
        self.audit_on(
            &caller.user_id,
            "inventory.imported",
            "workspace",
            &settings.workspace_id,
            json!({ "rows": b.rows.len(), "parts": created.len(), "stock": stocked }),
        )
        .await;
        reply(&json!({ "ok": true, "created": created.len(), "stocked": stocked, "rows": plan }), 200)
    }

    // ---- TRC-07 ----------------------------------------------------------------------------

    fn export_bundle(&self, settings: &Settings, root: &str, with_tree: bool) -> Result<std::result::Result<Bundle, (u16, String)>> {
        let mut queue = vec![root.to_string()];
        let mut parts: Vec<BundlePart> = Vec::new();
        let mut trees = BTreeMap::new();
        while let Some(pid) = queue.pop() {
            if parts.iter().any(|p| p.id == pid) {
                continue;
            }
            if parts.len() >= bundle::MAX_PARTS {
                return Ok(Err((409, format!("the BOM tree has more than {} parts, too many for one bundle", bundle::MAX_PARTS))));
            }
            let Some((p, updated)) = self.load_part(&pid)? else { return Ok(Err((404, "no such part".into()))) };
            if p.void.is_some() {
                return Ok(Err((409, format!("{} is void, so it can't be exported", p.name))));
            }
            let s = self.sum(&p, updated)?;
            let rev = p.latest_locked().or(p.revisions.last());
            let (form, factors) = rev.map_or((p.form, p.factors.clone()), |r| (r.form, r.factors.clone()));
            let bom: Vec<BundleLine> = match (with_tree || pid == root, rev) {
                (true, Some(r)) => r
                    .bom
                    .iter()
                    .map(|l| BundleLine {
                        child: l.child_part_id.clone(),
                        qty: l.qty,
                        ref_des: l.ref_des.clone(),
                        notes: l.notes.clone(),
                        substitutes: l.substitutes.clone(),
                        blank: l.blank.clone(),
                        used_up: l.used_up,
                        split: l.split.clone(),
                    })
                    .collect(),
                _ => vec![],
            };
            if with_tree {
                for l in &bom {
                    queue.push(l.child.clone());
                    queue.extend(l.substitutes.iter().cloned());
                }
            }
            parts.push(BundlePart {
                id: p.id.clone(),
                ipn: s.ipn.clone(),
                kind: p.kind,
                name: p.name.clone(),
                is_mix: p.is_mix,
                tracking: p.tracking,
                manufacturer: p.manufacturer.clone(),
                mpn: p.mpn.clone(),
                description: rev.map_or(p.description.clone(), |r| r.description.clone()),
                form,
                factors,
                parameters: rev.map_or(p.parameters.clone(), |r| r.parameters.clone()),
                notes: p.notes.clone(),
                alternates: p.alternates.clone(),
                suppliers: p.suppliers.iter().filter(|l| l.revision_id.is_none()).cloned().collect(),
                photos: rev.map_or(p.photos.clone(), |r| r.photos.clone()),
                build_hours: p.build_hours,
                lead_days: p.lead_days,
                design_mass: rev.and_then(|r| r.design_mass),
                category: self.category_names(&mut trees, s.year, &s.category_id)?,
                bom,
                shape: p.shape,
                kerf: p.kerf,
            });
        }
        // Without the tree, the root's BOM lines point at parts that aren't in the bundle.
        if !with_tree {
            for p in &mut parts {
                p.bom.clear();
            }
        }
        // The client adds the workspace's name; the DO doesn't keep it.
        Ok(Ok(Bundle {
            format: bundle::FORMAT.into(),
            version: bundle::VERSION,
            source: bundle::Source { workspace_id: settings.workspace_id.clone(), workspace_name: String::new(), exported_ms: now() },
            root: root.to_string(),
            parts,
        }))
    }

    async fn import_bundle(&self, settings: &Settings, caller: &Caller, b: BundleBody) -> Result<Response> {
        let order = match bundle::order(&b.bundle) {
            Ok(o) => o,
            Err(e) => return fail(400, e),
        };
        if b.bundle.source.workspace_id == settings.workspace_id {
            return fail(409, "this bundle came from this workspace; copy the part instead");
        }
        for p in &b.bundle.parts {
            if let Err(e) = procedures_core::inv::part::check_photos(&p.photos) {
                return part_fail(e);
            }
        }
        let tree = self.current_tree(settings)?;
        let existing = self.live_parts()?;
        // PART-24: catalog parts already here (same MPN) are reused, not copied.
        let reuse = |p: &BundlePart| -> Option<&Part> {
            (p.kind == Kind::Catalogue && !p.mpn.trim().is_empty())
                .then(|| existing.iter().find(|e| e.kind == Kind::Catalogue && e.mpn.eq_ignore_ascii_case(p.mpn.trim())))
                .flatten()
        };
        let suggest = |p: &BundlePart| -> Option<String> {
            let want: Vec<String> = p.category.iter().map(|s| s.to_lowercase()).collect();
            tree.categories
                .iter()
                .filter(|c| tree.is_leaf(&c.id))
                .find(|c| tree.path(&c.id).unwrap_or_default().iter().map(|x| x.name.to_lowercase()).collect::<Vec<_>>() == want)
                .or_else(|| {
                    tree.categories
                        .iter()
                        .filter(|c| tree.is_leaf(&c.id))
                        .find(|c| want.last().is_some_and(|w| &c.name.to_lowercase() == w))
                })
                .map(|c| c.id.clone())
        };
        let mut plan = Vec::new();
        let mut missing = Vec::new();
        for &i in &order {
            let p = &b.bundle.parts[i];
            let chosen = b.categories.get(&p.id).cloned();
            if let Some(c) = &chosen {
                if tree.get(c).is_none() || !tree.is_leaf(c) {
                    return fail(400, format!("the category chosen for {} isn't one of this year's, with nothing under it", p.name));
                }
            }
            let reused = reuse(p);
            if reused.is_none() && chosen.is_none() {
                missing.push(p.name.clone());
            }
            plan.push(json!({
                "id": p.id, "ipn": p.ipn, "name": p.name, "kind": p.kind, "category": p.category,
                "reuse": reused.map(|e| json!({ "id": e.id, "ipn": e.current_ipn(), "name": e.name })),
                "suggested_category_id": if reused.is_none() { suggest(p) } else { None },
                "category_id": chosen,
            }));
        }
        if !b.apply || !missing.is_empty() {
            let ok = missing.is_empty();
            return reply(
                &json!({ "ok": ok, "parts": plan, "source": b.bundle.source, "error": (!ok).then(|| format!("choose a category for: {}", missing.join(", "))) }),
                if ok || !b.apply { 200 } else { 422 },
            );
        }

        // Children first: each part's BOM can point at its children's new ids.
        let mut new_ids: BTreeMap<String, (String, Option<String>)> = BTreeMap::new();
        let mut next = settings.clone();
        let t = now();
        let mut created = Vec::new();
        let mut root_new = None;
        for &i in &order {
            let src = &b.bundle.parts[i];
            if let Some(e) = reuse(src) {
                new_ids.insert(src.id.clone(), (e.id.clone(), None));
                if src.id == b.bundle.root {
                    root_new = Some(e.id.clone());
                }
                continue;
            }
            let new = NewPart {
                kind: src.kind,
                name: src.name.clone(),
                category_id: b.categories[&src.id].clone(),
                form: src.form,
                factors: src.factors.clone(),
                tracking: src.tracking,
                is_mix: src.is_mix,
                source: None,
                description: src.description.clone(),
                manufacturer: src.manufacturer.clone(),
                mpn: src.mpn.clone(),
                copied_from: None,
                parameters: vec![],
                shape: src.shape,
                tare: None,
            };
            let (mut part, n) = match create(&next.scheme, &tree, next.next_number, new, id()?, id()?) {
                Ok(x) => x,
                Err(e) => return part_fail(e),
            };
            next.next_number = n;
            part.notes = src.notes.clone();
            part.alternates = src.alternates.clone();
            part.build_hours = src.build_hours;
            part.lead_days = src.lead_days;
            part.suppliers = src.suppliers.iter().map(|l| SupplierListing { revision_id: None, ..l.clone() }).collect();
            part.imported_from = Some(ImportedFrom {
                workspace_id: b.bundle.source.workspace_id.clone(),
                workspace_name: b.bundle.source.workspace_name.clone(),
                part_id: src.id.clone(),
                ipn: src.ipn.clone(),
            });
            let mut lines = Vec::new();
            for l in &src.bom {
                let (child, child_rev) = new_ids[&l.child].clone();
                lines.push(procedures_core::inv::bom::BomLine {
                    id: id()?,
                    child_part_id: child,
                    child_revision_id: child_rev,
                    qty: l.qty,
                    ref_des: l.ref_des.clone(),
                    notes: l.notes.clone(),
                    substitutes: l.substitutes.iter().map(|s| new_ids[s].0.clone()).collect(),
                    blank: l.blank.clone(),
                    used_up: l.used_up,
                    split: l.split.clone(),
                });
            }
            match part.revisions.first_mut() {
                Some(r) => {
                    r.parameters = src.parameters.clone();
                    r.photos = src.photos.clone();
                    r.design_mass = src.design_mass;
                    r.bom = lines;
                }
                None => {
                    part.parameters = src.parameters.clone();
                    part.photos = src.photos.clone();
                }
            }
            self.save_settings(&next)?;
            let sum = self.save_part(&part, t)?;
            self.append(
                &next,
                &caller.user_id,
                t,
                LedgerBody::PartCreated { part_id: part.id.clone(), ipn: sum.ipn.clone(), snapshot: json!(part) },
            )?;
            new_ids.insert(src.id.clone(), (part.id.clone(), part.revisions.first().map(|r| r.id.clone())));
            if src.id == b.bundle.root {
                root_new = Some(part.id.clone());
            }
            created.push((part.id.clone(), sum.ipn.clone(), src.ipn.clone()));
        }
        self.broadcast(&json!({ "type": "parts" }).to_string());
        for (pid, ipn, from) in &created {
            self.audit(
                &caller.user_id,
                "part.created",
                pid,
                json!({ "ipn": ipn, "from": "bundle", "source_ipn": from, "source_workspace": b.bundle.source.workspace_id }),
            )
            .await;
        }
        reply(&json!({ "ok": true, "created": created.len(), "reused": order.len() - created.len(), "root": root_new }), 200)
    }
}

fn listing(id: String, supplier: &str, sku: &str, url: &str, unit: &str) -> Result<SupplierListing> {
    Ok(serde_json::from_value(json!({
        "id": id, "supplier": supplier.chars().take(200).collect::<String>(), "sku": sku.chars().take(200).collect::<String>(),
        "url": if url.starts_with("https://") || url.starts_with("http://") { url.chars().take(2_000).collect::<String>() } else { String::new() },
        "pack_amount": "1", "pack_unit": unit,
    }))?)
}

fn csv_response(body: String, file: &str) -> Result<Response> {
    let headers = Headers::new();
    headers.set("Content-Type", "text/csv; charset=utf-8")?;
    headers.set("Content-Disposition", &format!("attachment; filename=\"{file}\""))?;
    Ok(Response::ok(body)?.with_headers(headers))
}
