//! Make (§26) in the Workspace DO: what a procedure makes and uses, the pick panel, and the
//! atomic, idempotent completion posting (MAKE-01..10, INV-02).
//!
//! Internal routes (`internal/make/...`) are reached only by the Worker and the Run DO: they
//! need the `X-Internal` header, which the browser-facing forwarder never sets.

use super::{fail, id, now, reply, Caller, Settings, WorkspaceRoom};
use procedures_core::event::{MakeOutcome, PartPick, Scrap};
use procedures_core::inv::bom::{derive_inputs, Input, InputMode, PlannedLine};
use procedures_core::inv::ipn::Kind;
use procedures_core::inv::make::{prefill, Candidate, PieceSim};
use procedures_core::inv::part::Part;
use procedures_core::inv::qty::Qty;
use procedures_core::inv::raw::{Blank, Size};
use procedures_core::inv::serials::Series;
use procedures_core::inv::stock::{NewPiece, Status, StockItem, StockOp, Tracking, UsedFor};
use procedures_core::inv::units::to_canonical;
use procedures_core::revision::{MakeLine, MakeSpec};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use worker::*;

/// A derived input's stable key: the pick panel and the posting agree on it.
pub(super) fn input_key(i: &Input) -> String {
    let mode = match i.mode {
        InputMode::Consume => "use",
        InputMode::Install => "install",
        InputMode::Uninstall => "remove",
    };
    let base = format!("{mode}:{}:{}:{}", i.part_id, i.revision_id.as_deref().unwrap_or(""), i.via_mix.as_deref().unwrap_or(""));
    // RAW-09: each blank size is its own input. Keys without one stay as they were.
    let key = match &i.blank {
        Some(b) => format!("{base}:{}", serde_json::to_string(b).unwrap_or_default()),
        None => base,
    };
    // BOM-11: what the outputs are split out of is its own input.
    if i.split {
        format!("{key}:split")
    } else {
        key
    }
}

/// RAW-10: the order pieces are offered and taken in for a blank: those already its size
/// (preferred) first, then by how many cuts each blank needs, then smallest (offcuts before full
/// lengths), then oldest.
fn rank_for(blank: &Blank) -> impl Fn(&StockItem, &StockItem) -> std::cmp::Ordering + '_ {
    move |a, b| {
        let cuts = |i: &StockItem| i.size.as_ref().and_then(|s| s.cuts_per_blank(blank)).unwrap_or(u32::MAX);
        let v = |i: &StockItem| i.size.as_ref().map_or(f64::MAX, Size::volume_mm3);
        cuts(a).cmp(&cuts(b)).then(v(a).total_cmp(&v(b))).then(a.created_ms.cmp(&b.created_ms)).then(a.id.cmp(&b.id))
    }
}

#[derive(Deserialize)]
struct SpecBody {
    spec: MakeSpec,
    /// MAKE-04/05: the inputs part and number checks are linked to.
    #[serde(default)]
    verification_inputs: Vec<String>,
}

#[derive(Deserialize)]
struct Linked {
    input: String,
    value: String,
    #[serde(default)]
    unit: Option<String>,
}

#[derive(Deserialize)]
struct Picked {
    input: String,
    picks: Vec<PartPick>,
}

#[derive(Deserialize)]
struct PlanBody {
    spec: MakeSpec,
    /// The numbers reserved for this run when it started are the ones it will get.
    #[serde(default)]
    run_id: Option<String>,
    #[serde(default)]
    part_picks: Vec<Picked>,
    #[serde(default)]
    linked: Vec<Linked>,
    /// MAKE-07: how many of each output were made (good + scrapped): what was used is planned
    /// for that many instead.
    #[serde(default)]
    made: Option<Vec<String>>,
}

#[derive(Deserialize, Serialize, Clone)]
pub(super) struct ItemPick {
    item_id: String,
    #[serde(default)]
    qty: Option<String>,
    #[serde(default)]
    to_location_id: Option<String>,
}

#[derive(Deserialize, Serialize, Clone)]
pub(super) struct InPicks {
    key: String,
    picks: Vec<ItemPick>,
}

#[derive(Deserialize, Serialize, Clone)]
pub(super) struct OutPick {
    index: usize,
    good: String,
    #[serde(default)]
    scrapped: Option<String>,
    #[serde(default)]
    reason: Option<String>,
    location_id: String,
}

#[derive(Deserialize, Serialize, Clone)]
pub(super) struct MixWaste {
    part_id: String,
    waste: String,
}

#[derive(Deserialize, Serialize, Clone)]
pub(super) struct Measurement {
    label: String,
    value: String,
    #[serde(default)]
    unit: Option<String>,
}

/// What the client sends to complete a run that touches stock (MAKE-07).
#[derive(Deserialize, Serialize, Clone)]
#[serde(deny_unknown_fields)]
pub struct Completion {
    pub inputs: Vec<InPicks>,
    pub outputs: Vec<OutPick>,
    #[serde(default)]
    pub install_into: Option<String>,
    #[serde(default)]
    pub mixes: Vec<MixWaste>,
    /// MAKE-07: the person confirmed making more than planned.
    #[serde(default)]
    pub over_plan: bool,
}

/// MAKE-12: stock taken for a run before it's done (picked and cut at the start).
#[derive(Deserialize)]
struct TakeBody {
    take_id: String,
    run_id: String,
    title: String,
    spec: MakeSpec,
    inputs: Vec<InPicks>,
}

/// MAKE-13: a canceled run's stock: each line back to stock (`good`, the default) or scrapped.
#[derive(Deserialize)]
struct ReleaseBody {
    run_id: String,
    title: String,
    #[serde(default)]
    lines: Vec<ReleaseLine>,
}

#[derive(Deserialize)]
struct ReleaseLine {
    id: String,
    #[serde(rename = "as")]
    outcome: String,
}

/// One row of `run_takes`.
#[derive(Deserialize, Serialize, Clone)]
struct Taken {
    id: String,
    key: String,
    item_id: String,
    qty: String,
    location_id: String,
    label: String,
}

/// What one pick does to stock, or why it can't (status, message).
type PickOps = std::result::Result<(Vec<StockOp>, Vec<(String, Qty)>), (u16, String)>;

#[derive(Deserialize)]
struct PostBody {
    completion_id: String,
    run_id: String,
    title: String,
    spec: MakeSpec,
    completion: Completion,
    #[serde(default)]
    measurements: Vec<Measurement>,
}

#[derive(Deserialize)]
struct ReserveBody {
    run_id: String,
    spec: MakeSpec,
}

#[derive(Deserialize)]
struct Held {
    part_id: String,
    series: String,
    number: String,
}

/// One output's reserved numbers, as the run page shows them.
#[derive(Serialize)]
pub struct ReservedOutput {
    part_id: String,
    name: String,
    ipn: String,
    serials: Vec<String>,
    lot: Option<String>,
}

#[derive(Deserialize)]
struct RegisterBody {
    procedure_id: String,
    revision_id: String,
    letter: String,
    title: String,
    spec: Option<MakeSpec>,
}

/// The derived view of a spec: every line resolved, inputs expanded, and what's wrong with it.
struct Derived {
    parts: BTreeMap<String, Part>,
    outputs: Vec<PlannedLine>,
    inputs: Vec<Input>,
    /// Blocks locking (MAKE-03) and completing.
    problems: Vec<String>,
    /// Shown, never blocking: "Makes a superseded revision".
    notes: Vec<String>,
    /// MAKE-14: each line of a superseded revision, and the latest locked one to bump it to.
    stale: Vec<Value>,
}

fn qty_of(l: &MakeLine) -> Qty {
    Qty::parse(&l.qty).unwrap_or_default()
}

fn planned(l: &MakeLine) -> PlannedLine {
    PlannedLine { part_id: l.part_id.clone(), revision_id: l.revision_id.clone(), qty: qty_of(l), blank: l.blank.clone() }
}

/// MAKE-07: the spec as if `made[i]` of output `i` were planned (nothing made: no line), so what
/// it uses follows what was really made, scrap included.
fn scaled(spec: &MakeSpec, made: &[Qty]) -> MakeSpec {
    let mut s = spec.clone();
    s.outputs = spec
        .outputs
        .iter()
        .zip(made.iter().copied().chain(std::iter::repeat(Qty::ZERO)))
        .filter(|(_, n)| n.is_positive())
        .map(|(l, n)| MakeLine { qty: n.to_string(), ..l.clone() })
        .collect();
    s
}

impl WorkspaceRoom {
    pub(super) fn init_make_schema(&self) -> Result<()> {
        let sql = self.sql();
        // INV-02: one posting per completion event, whatever the retries.
        sql.exec("CREATE TABLE IF NOT EXISTS run_posts (completion_id TEXT PRIMARY KEY, run_id TEXT NOT NULL, json TEXT NOT NULL)", None)?;
        // MAKE-09
        sql.exec(
            "CREATE TABLE IF NOT EXISTS batches (id TEXT PRIMARY KEY, part_id TEXT NOT NULL, number TEXT NOT NULL, run_id TEXT NOT NULL, json TEXT NOT NULL)",
            None,
        )?;
        sql.exec("CREATE INDEX IF NOT EXISTS batches_part ON batches(part_id)", None)?;
        // MAKE-03, TRC-01: which locked procedure revisions make or use which parts.
        sql.exec(
            "CREATE TABLE IF NOT EXISTS proc_refs (procedure_id TEXT NOT NULL, revision_id TEXT NOT NULL, letter TEXT NOT NULL, title TEXT NOT NULL,
               part_id TEXT NOT NULL, part_rev_id TEXT, role TEXT NOT NULL, PRIMARY KEY (procedure_id, revision_id, part_id, role))",
            None,
        )?;
        sql.exec("CREATE INDEX IF NOT EXISTS proc_refs_part ON proc_refs(part_id)", None)?;
        // Serial and lot numbers given to a run when it starts, so they can be written on the
        // part before it's finished. Taken for good: an abandoned run's numbers aren't reused,
        // since they may already be on something.
        sql.exec(
            "CREATE TABLE IF NOT EXISTS reserved (part_id TEXT NOT NULL, series TEXT NOT NULL, number TEXT NOT NULL, run_id TEXT NOT NULL,
               seq INTEGER NOT NULL, created_ms INTEGER NOT NULL, PRIMARY KEY (part_id, series, number))",
            None,
        )?;
        sql.exec("CREATE INDEX IF NOT EXISTS reserved_run ON reserved(run_id)", None)?;
        // MAKE-12/12: what was taken for a run before it was done, and, when it was canceled,
        // whether each went back to stock or was scrapped.
        sql.exec(
            "CREATE TABLE IF NOT EXISTS run_takes (id TEXT PRIMARY KEY, take_id TEXT NOT NULL, run_id TEXT NOT NULL, key TEXT NOT NULL,
               item_id TEXT NOT NULL, qty TEXT NOT NULL, location_id TEXT NOT NULL, label TEXT NOT NULL, released TEXT, created_ms INTEGER NOT NULL)",
            None,
        )?;
        sql.exec("CREATE INDEX IF NOT EXISTS run_takes_run ON run_takes(run_id)", None)?;
        Ok(())
    }

    fn derive(&self, spec: &MakeSpec, verification_inputs: &[String]) -> Result<Derived> {
        let mut problems = Vec::new();
        let mut notes = Vec::new();
        let mut stale = Vec::new();
        let ids: Vec<String> = spec.lines().map(|l| l.part_id.clone()).collect();
        let (cat, parts) = self.catalog_for(vec![], &ids)?;
        let name = |id: &str| parts.get(id).map_or_else(|| id.to_string(), |p| p.name.clone());
        let lists: [(&str, &Vec<MakeLine>); 4] =
            [("makes", &spec.outputs), ("uses", &spec.materials), ("installs", &spec.installs), ("removes", &spec.uninstalls)];
        for (verb, list) in lists {
            for l in list {
                let Some(p) = parts.get(&l.part_id) else {
                    problems.push(format!("It {verb} a part that isn't in this workspace."));
                    continue;
                };
                if p.void.is_some() {
                    problems.push(format!("{} is void.", p.name));
                }
                match (p.kind, &l.revision_id) {
                    (Kind::Designed, None) => problems.push(format!("Choose which revision of {} it {verb}.", p.name)),
                    (Kind::Designed, Some(r)) => match p.revision(r) {
                        None => problems.push(format!("{} has no such revision.", p.name)),
                        Some(rev) if !rev.locked => problems.push(format!("Rev {} of {} is a draft: lock it first.", rev.letter, p.name)),
                        Some(rev) => {
                            if let Some(latest) = p.latest_locked().filter(|x| x.id != rev.id) {
                                stale.push(json!({
                                    "list": verb,
                                    "part_id": p.id,
                                    "name": p.name,
                                    "from": rev.letter,
                                    "to": latest.letter,
                                    "to_revision_id": latest.id,
                                    "to_ipn": latest.ipn,
                                }));
                                notes.push(format!(
                                    "{} a superseded revision: {} Rev {}.",
                                    if verb == "makes" { "Makes" } else { "Uses" },
                                    p.name,
                                    rev.letter
                                ));
                            }
                        }
                    },
                    (Kind::Catalogue | Kind::Raw, Some(_)) => {
                        problems.push(format!("{} is a {} part and has no revisions.", p.name, p.kind.name()))
                    }
                    (Kind::Catalogue | Kind::Raw, None) => {}
                }
                if matches!(verb, "installs" | "removes") && p.tracking != Tracking::Serial {
                    problems.push(format!("Only serial parts are installed or removed; {} is used up instead.", p.name));
                }
                // RAW-09: a material cut from raw stock gives its blank and a whole number of them.
                match (verb, p.kind, &l.blank) {
                    // RAW-15: a liquid is measured out, not cut.
                    ("uses", Kind::Raw, None) if p.shape.is_some() => {
                        problems.push(format!("Give the size of the blank cut from {}.", p.name))
                    }
                    ("uses", Kind::Raw, Some(b)) if p.shape.is_some() => {
                        if let Some(Err(e)) = p.shape.map(|s| b.validate(s)) {
                            problems.push(format!("{}: {e}.", p.name));
                        }
                        if !qty_of(l).is_whole() {
                            problems.push(format!("{} is cut into whole blanks: give a whole number.", p.name));
                        }
                    }
                    (_, _, Some(_)) => problems.push(format!("Only a raw material it uses has a blank size, not {}.", p.name)),
                    _ => {}
                }
                if verb == "makes" && p.kind == Kind::Raw {
                    problems.push(format!("{} is raw material: it's bought, not made by a run.", p.name));
                }
                if verb == "makes" && p.is_mix {
                    problems.push(format!("{} is a recipe: it's made and used inside the run, never as an output.", p.name));
                }
            }
        }
        let outputs: Vec<PlannedLine> = spec.outputs.iter().map(planned).collect();
        let inputs = if problems.is_empty() {
            let m: Vec<PlannedLine> = spec.materials.iter().map(planned).collect();
            let i: Vec<PlannedLine> = spec.installs.iter().map(planned).collect();
            let u: Vec<PlannedLine> = spec.uninstalls.iter().map(planned).collect();
            let fit: BTreeMap<String, bool> = spec.fit.iter().map(|f| (f.part_id.clone(), f.used_up)).collect();
            match derive_inputs(&cat, &outputs, &m, &i, &u, &fit) {
                Ok(x) => x,
                Err(e) => {
                    problems.push(e.to_string());
                    vec![]
                }
            }
        } else {
            vec![]
        };
        // MAKE-03: what a mix expands into must be locked too.
        for i in &inputs {
            if let (Some(p), Some(r)) = (parts.get(&i.part_id), i.revision_id.as_deref()) {
                if p.revision(r).is_some_and(|r| !r.locked) {
                    problems.push(format!(
                        "{} uses a draft revision of {}: lock it first.",
                        i.via_mix.as_deref().map(name).unwrap_or_default(),
                        p.name
                    ));
                }
            }
        }
        // BOM-11: splitting something also gives the other parts split out of it.
        for i in inputs.iter().filter(|i| i.split) {
            for (sibling, per) in self.split_siblings(&i.part_id)? {
                if !outputs.iter().any(|o| o.part_id == sibling.id) {
                    notes.push(format!(
                        "Splitting {} also gives {} {}: add it to what this makes, or scrap it when the run is completed.",
                        name(&i.part_id),
                        per,
                        sibling.name
                    ));
                }
            }
        }
        for v in verification_inputs {
            if !inputs.iter().any(|i| &i.part_id == v) {
                problems.push(format!("A check picks stock for {}, which this procedure doesn't use.", name(v)));
            }
        }
        Ok(Derived { parts, outputs, inputs, problems, notes, stale })
    }

    fn part_line(&self, parts: &BTreeMap<String, Part>, part_id: &str, rev: Option<&str>) -> Value {
        let p = parts.get(part_id);
        let r = p.and_then(|p| rev.and_then(|r| p.revision(r)));
        json!({
            "part_id": part_id,
            "revision_id": rev,
            "name": p.map(|p| p.name.clone()),
            "ipn": r.map_or_else(|| p.map(|p| p.current_ipn().to_string()).unwrap_or_default(), |r| r.ipn.clone()),
            "letter": r.map(|r| r.letter.clone()),
            "unit": p.map(|p| p.effective_form().0.canonical_unit()),
            "tracking": p.map(|p| p.tracking),
            // RUN-01a: a newer revision is locked, or the part is obsolete; starting a run says so.
            "superseded_by": p.zip(r).and_then(|(p, r)| r.superseded_by.as_deref().and_then(|s| p.revision(s)).map(|s| s.letter.clone())),
            "obsolete": p.is_some_and(|p| p.obsolete),
        })
    }

    /// RAW-12: the categories of what a run makes: a piece reserved for one of them may be cut.
    fn run_users(&self, d: &Derived) -> Result<Vec<Vec<String>>> {
        self.paths_of(d.outputs.iter().filter_map(|o| d.parts.get(&o.part_id)))
    }

    fn derived_view(&self, d: &Derived) -> Result<Value> {
        let outputs: Vec<Value> = d
            .outputs
            .iter()
            .map(|o| {
                let mut v = self.part_line(&d.parts, &o.part_id, o.revision_id.as_deref());
                v["qty"] = json!(o.qty);
                v
            })
            .collect();
        let mut inputs = Vec::new();
        let users = self.run_users(d)?;
        for i in &d.inputs {
            let mut v = self.part_line(&d.parts, &i.part_id, i.revision_id.as_deref());
            let (have, have_preferred) = match i.mode {
                InputMode::Uninstall => (self.installed_count(&i.part_id, i.revision_id.as_deref())?, None),
                _ => self.available_for(&i.part_id, i.revision_id.as_deref(), i.blank.as_ref(), &users)?,
            };
            let short = if have < i.qty { i.qty.checked_sub(have).unwrap_or_default() } else { Qty::ZERO };
            v["key"] = json!(input_key(i));
            v["qty"] = json!(i.qty);
            v["mode"] = json!(i.mode);
            v["via_mix"] = json!(i.via_mix.as_deref().map(|m| d.parts.get(m).map_or(m.to_string(), |p| p.name.clone())));
            v["have"] = json!(have);
            v["short"] = json!(short);
            v["blank"] = json!(i.blank);
            v["have_preferred"] = json!(have_preferred);
            v["shape"] = json!(d.parts.get(&i.part_id).and_then(|p| p.shape));
            // BOM-10/11: how its BOM says it goes in, and whether the outputs are split out of it.
            v["bom_mode"] = json!(i.bom_mode);
            v["split"] = json!(i.split);
            inputs.push(v);
        }
        Ok(json!({ "outputs": outputs, "inputs": inputs, "problems": d.problems, "notes": d.notes, "stale": d.stale }))
    }

    fn installed_count(&self, part_id: &str, rev: Option<&str>) -> Result<Qty> {
        let n = self
            .items_where("part_id = ? AND status = 'installed'", vec![part_id.into()], 10_000)?
            .into_iter()
            .filter(|i| rev.is_none() || i.revision_id.as_deref() == rev)
            .count();
        Ok(Qty::whole(n as i64))
    }

    /// Items that can supply an input, best first is decided by `prefill`.
    fn candidates(&self, i: &Input) -> Result<Vec<StockItem>> {
        let status = if i.mode == InputMode::Uninstall { "installed" } else { "ok" };
        let extra = if i.mode == InputMode::Uninstall { "" } else { " AND location_id IS NOT NULL AND installed_in IS NULL" };
        Ok(self
            .items_where(&format!("part_id = ? AND status = '{status}'{extra} ORDER BY created_ms"), vec![i.part_id.as_str().into()], 500)?
            .into_iter()
            .filter(|it| i.revision_id.is_none() || it.revision_id == i.revision_id)
            .collect())
    }

    /// MAKE-04: a scanned code is an item id, or a serial/lot of the input's part.
    fn resolve_code(&self, cands: &[StockItem], code: &str) -> Option<String> {
        let c = code.trim();
        cands
            .iter()
            .find(|it| {
                it.id == c
                    || it.serial.as_deref().is_some_and(|s| s.eq_ignore_ascii_case(c))
                    || it.lot.as_deref().is_some_and(|l| l.eq_ignore_ascii_case(c))
                    || (it.piece.is_some() && it.code().is_some_and(|k| k.eq_ignore_ascii_case(c)))
            })
            .map(|it| it.id.clone())
    }

    /// MAKE-07: the pick panel, pre-filled from part checks, then linked numbers, then the
    /// planned quantities taken earliest-expiring first, then oldest.
    fn plan(&self, b: PlanBody) -> Result<Response> {
        let d = self.derive(&b.spec, &[])?;
        let mut view = self.derived_view(&d)?;
        // MAKE-07: what was used, planned for what was really made.
        let d_in = match &b.made {
            Some(m) => self.derive(&scaled(&b.spec, &m.iter().map(|x| Qty::parse(x).unwrap_or_default()).collect::<Vec<_>>()), &[])?,
            None => self.derive(&b.spec, &[])?,
        };
        // MAKE-12: what was taken for this run already; only the rest is still to pick.
        let taken = match &b.run_id {
            Some(r) => self.taken_for(r)?,
            None => Vec::new(),
        };
        let mut inputs_view = self.derived_view(&d_in)?["inputs"].clone();
        let mut serial_next: BTreeMap<String, u32> = BTreeMap::new();
        let mut lines = Vec::new();
        // RAW-10: one simulation across the inputs, so two cutting from one piece don't count it twice.
        let mut sim = PieceSim::default();
        let mut sim_n = 0u32;
        let users = self.run_users(&d)?;
        for (idx, i) in d_in.inputs.iter().enumerate() {
            let key = input_key(i);
            let mine: Vec<&Taken> = taken.iter().filter(|t| t.key == key).collect();
            let got = mine.iter().fold(Qty::ZERO, |a, t| a.checked_add(Qty::parse(&t.qty).unwrap_or_default()).unwrap_or(a));
            let remaining = i.qty.checked_sub(got).filter(|q| q.is_positive()).unwrap_or(Qty::ZERO);
            if let Some(v) = inputs_view.get_mut(idx) {
                v["taken"] = json!(mine);
                v["taken_qty"] = json!(got);
                v["remaining"] = json!(remaining);
                // Taken at the start (MAKE-12): only what's used as it is, not via a recipe or fitted.
                v["takeable"] = json!(i.mode == InputMode::Consume && i.via_mix.is_none());
            }
            let mut cands = self.candidates(i)?;
            let tracking = d_in.parts.get(&i.part_id).map_or(Tracking::None, |p| p.tracking);
            // RAW-10: pieces the blank fits, smallest first, picked in blanks.
            if let Some(blank) = &i.blank {
                let kerf = d_in.parts.get(&i.part_id).map_or(Qty::ZERO, Part::kerf_mm);
                cands.retain(|it| it.size.as_ref().is_some_and(|s| s.fits(blank)));
                // RAW-12: not pieces kept for another category.
                let mut kept = Vec::new();
                for it in &cands {
                    kept.push(self.kept_from(it, &users)?);
                }
                let mut k = kept.into_iter();
                cands.retain(|_| !k.next().unwrap_or(false));
                cands.sort_by(rank_for(blank));
                let mut left = remaining.micro() / 1_000_000;
                let mut picks: Vec<(String, Qty)> = Vec::new();
                let mut source = "plan";
                // MAKE-04: pieces recorded at a part check (picked or scanned) come first, in blanks.
                if let Some(pp) = b.part_picks.iter().find(|p| p.input == i.part_id && !p.picks.is_empty()).filter(|_| left > 0) {
                    for p in &pp.picks {
                        let item = p.item_id.clone().or_else(|| p.code.as_deref().and_then(|c| self.resolve_code(&cands, c)));
                        let n = Qty::parse(&p.qty).map_or(0, |q| q.micro() / 1_000_000);
                        if let (Some(item), true) = (item, n > 0) {
                            if let Some(it) = cands.iter().find(|c| c.id == item) {
                                for _ in 0..n {
                                    sim_n += 1;
                                    if sim.cut_one(it, blank, kerf, format!("plan-{sim_n}")).is_none() {
                                        break;
                                    }
                                }
                                picks.push((item, Qty::whole(n as i64)));
                            }
                        }
                    }
                    left = 0;
                    source = "check";
                }
                for it in &cands {
                    let mut got = 0i64;
                    while left > 0 {
                        sim_n += 1;
                        if sim.cut_one(it, blank, kerf, format!("plan-{sim_n}")).is_none() {
                            break;
                        }
                        got += 1;
                        left -= 1;
                    }
                    if got > 0 {
                        picks.push((it.id.clone(), Qty::whole(got)));
                    }
                }
                lines.push(json!({
                    "index": idx,
                    "source": source,
                    "tracking": tracking,
                    "picks": picks.iter().map(|(id, q)| json!({ "item_id": id, "qty": q })).collect::<Vec<_>>(),
                    "candidates": cands.iter().map(|it| {
                        let (per, exact) = it.size.as_ref().map_or((0, true), |s| s.yield_of(blank, kerf));
                        json!({
                            "item_id": it.id, "label": it.code().unwrap_or_default(), "name": it.name,
                            "qty": Qty::from_micro(per as i128 * (it.qty.micro() / 1_000_000) * 1_000_000),
                            "pieces": it.qty, "size": it.size, "per_piece": per, "exact": exact, "expiry": it.expiry,
                            "cuts": it.size.as_ref().and_then(|s| s.cuts_per_blank(blank)),
                            "location": it.location_id.as_deref().map(|l| location_path(self, l)),
                        })
                    }).collect::<Vec<_>>(),
                    "kerf": kerf,
                }));
                continue;
            }
            let mut picks: Vec<(String, Qty)> = Vec::new();
            let mut source = "plan";
            if let Some(pp) = b.part_picks.iter().find(|p| p.input == i.part_id && !p.picks.is_empty()).filter(|_| remaining.is_positive())
            {
                for p in &pp.picks {
                    let item = p.item_id.clone().or_else(|| p.code.as_deref().and_then(|c| self.resolve_code(&cands, c)));
                    if let (Some(item), Some(q)) = (item, Qty::parse(&p.qty)) {
                        picks.push((item, q));
                    }
                }
                source = "check";
            }
            if picks.is_empty() && remaining.is_positive() {
                let linked = b.linked.iter().find(|l| l.input == i.part_id).and_then(|l| {
                    let p = d_in.parts.get(&i.part_id)?;
                    let (form, factors) = p.effective_form();
                    to_canonical(form, factors, &l.value, l.unit.as_deref().unwrap_or("")).ok().or_else(|| Qty::parse(&l.value))
                });
                let need = match linked {
                    Some(q) => {
                        source = "number";
                        q
                    }
                    None => remaining,
                };
                let c: Vec<Candidate> = cands
                    .iter()
                    .map(|it| Candidate { item_id: it.id.clone(), qty: it.qty, expiry: it.expiry.clone(), created_ms: it.created_ms })
                    .collect();
                picks = prefill(&c, need);
            }
            let label = |it: &StockItem| it.serial.clone().or(it.lot.clone()).unwrap_or_else(|| "Quantity only".into());
            lines.push(json!({
                "index": idx,
                "source": source,
                "tracking": tracking,
                "picks": picks.iter().map(|(id, q)| json!({ "item_id": id, "qty": q })).collect::<Vec<_>>(),
                "candidates": cands.iter().map(|it| json!({
                    "item_id": it.id, "label": label(it), "name": it.name, "qty": it.qty, "expiry": it.expiry,
                    "location": it.location_id.as_deref().map(|l| location_path(self, l)),
                })).collect::<Vec<_>>(),
            }));
        }
        let mut outs = Vec::new();
        let held = match &b.run_id {
            Some(r) => self.reserved_for(r)?,
            None => Vec::new(),
        };
        let mut serial_used: BTreeMap<String, usize> = BTreeMap::new();
        for o in &d.outputs {
            let tracking = d.parts.get(&o.part_id).map_or(Tracking::None, |p| p.tracking);
            let n = (o.qty.micro() / 1_000_000).max(1) as usize;
            let own: Vec<&Held> = held.iter().filter(|h| h.part_id == o.part_id).collect();
            let next = match tracking {
                Tracking::Serial if own.iter().any(|h| h.series == "serial") => {
                    let used = serial_used.entry(o.part_id.clone()).or_default();
                    let first = own.iter().filter(|h| h.series == "serial").nth(*used).map(|h| h.number.clone());
                    *used += n;
                    first
                }
                Tracking::Lot if own.iter().any(|h| h.series == "lot") => own.iter().find(|h| h.series == "lot").map(|h| h.number.clone()),
                Tracking::Serial => {
                    let first = self.next_serial(&o.part_id, &mut serial_next)?;
                    let n = (o.qty.micro() / 1_000_000).max(1) as u32;
                    for _ in 1..n {
                        self.next_serial(&o.part_id, &mut serial_next)?;
                    }
                    Some(Series::Serial.format(first))
                }
                Tracking::Lot => Some(self.next_number(&o.part_id, Series::Lot)?),
                Tracking::None => None,
            };
            outs.push(json!({ "tracking": tracking, "next": next }));
        }
        view["inputs"] = inputs_view;
        view["picks"] = json!(lines);
        view["output_plan"] = json!(outs);
        view["mixes"] = json!(self.mix_amounts(&d_in).into_iter().map(|(m, q)| json!({ "part_id": m, "name": d.parts.get(&m).map(|p| p.name.clone()), "mixed": q, "unit": d.parts.get(&m).map(|p| p.effective_form().0.canonical_unit()) })).collect::<Vec<_>>());
        // Where outputs and removed parts can go.
        let mut locs: Vec<Value> = Vec::new();
        for id in self.location_ids()? {
            locs.push(json!({ "id": id, "path": location_path(self, &id) }));
        }
        locs.sort_by_key(|l| l["path"].to_string());
        view["locations"] = json!(locs);
        // MAKE-02: a repair installs into an existing serial item when nothing serial is made.
        let makes_serial = d.outputs.iter().any(|o| d.parts.get(&o.part_id).is_some_and(|p| p.tracking == Tracking::Serial));
        let installs = d.inputs.iter().any(|i| i.mode == InputMode::Install);
        let mut targets: Vec<Value> = Vec::new();
        if installs && !makes_serial {
            for it in
                self.items_where("serial IS NOT NULL AND status IN ('ok', 'installed', 'damaged') ORDER BY created_ms DESC", vec![], 300)?
            {
                let name = self.load_part(&it.part_id)?.map(|(p, _)| p.name).unwrap_or_default();
                targets.push(json!({ "item_id": it.id, "label": format!("{name} {}", it.serial.clone().unwrap_or_default()) }));
            }
        }
        view["install_targets"] = json!(targets);
        reply(&view, 200)
    }

    /// BOM-11: the parts whose latest revision is split out of `part_id`, with how many each
    /// one gives.
    fn split_siblings(&self, part_id: &str) -> Result<Vec<(Part, Qty)>> {
        #[derive(Deserialize)]
        struct Row {
            parent_id: String,
        }
        let rows: Vec<Row> =
            self.sql().exec("SELECT DISTINCT parent_id FROM bom_edges WHERE child_id = ? LIMIT 200", vec![part_id.into()])?.to_array()?;
        let mut out = Vec::new();
        for r in rows {
            let Some((p, _)) = self.load_part(&r.parent_id)? else { continue };
            if p.void.is_some() {
                continue;
            }
            let per = p
                .latest_locked()
                .or(p.revisions.last())
                .and_then(|rev| rev.bom.iter().find(|l| l.child_part_id == part_id).and_then(|l| l.split.as_ref()).map(|s| s.per));
            if let Some(per) = per {
                out.push((p, per));
            }
        }
        Ok(out)
    }

    /// The numbers reserved for a run, in the order they were given.
    fn reserved_for(&self, run_id: &str) -> Result<Vec<Held>> {
        self.sql().exec("SELECT part_id, series, number FROM reserved WHERE run_id = ? ORDER BY seq", vec![run_id.into()])?.to_array()
    }

    /// LBL-07: a label printed during a run, before the item it names exists, is
    /// `{run}/{part}/{number}`: good while that number is reserved for that run.
    fn made_label(&self, id: &str) -> Result<Option<(String, String)>> {
        let mut it = id.splitn(3, '/');
        let (Some(run), Some(part), Some(number)) = (it.next(), it.next(), it.next()) else { return Ok(None) };
        if run.is_empty() || number.is_empty() {
            return Ok(None);
        }
        let held = self.reserved_for(run)?.iter().any(|h| h.part_id == part && h.number == number);
        Ok(held.then(|| (part.to_string(), number.to_string())))
    }

    /// The stock item such a label names once the run has made it: the part's item with that
    /// serial or lot (the first made, not a piece cut from it later).
    fn made_item(&self, id: &str) -> Result<Option<String>> {
        let Some((part, number)) = self.made_label(id)? else { return Ok(None) };
        let n = number.as_str();
        let found = self.items_where(
            "part_id = ? AND (serial = ? OR lot = ?) ORDER BY created_ms",
            vec![part.as_str().into(), n.into(), n.into()],
            1,
        )?;
        Ok(found.into_iter().next().map(|i| i.id))
    }

    /// Give a run that's starting the serial numbers (or lot) of what it makes. Idempotent: a
    /// retried start gets the same numbers back.
    fn reserve(&self, b: ReserveBody) -> Result<Response> {
        let d = self.derive(&b.spec, &[])?;
        let mut held = self.reserved_for(&b.run_id)?;
        if held.is_empty() {
            let t = now();
            let mut serial_next: BTreeMap<String, u32> = BTreeMap::new();
            let mut seq = 0i64;
            for o in &d.outputs {
                let Some(p) = d.parts.get(&o.part_id) else { continue };
                let numbers: Vec<(&str, String)> = match p.tracking {
                    Tracking::Serial if o.qty.is_whole() && o.qty.is_positive() => {
                        let mut v = Vec::new();
                        for _ in 0..(o.qty.micro() / 1_000_000).min(500) {
                            v.push(("serial", Series::Serial.format(self.next_serial(&p.id, &mut serial_next)?)));
                        }
                        v
                    }
                    Tracking::Lot => vec![("lot", self.next_number(&p.id, Series::Lot)?)],
                    _ => vec![],
                };
                for (series, number) in numbers {
                    seq += 1;
                    self.sql().exec(
                        "INSERT INTO reserved (part_id, series, number, run_id, seq, created_ms) VALUES (?, ?, ?, ?, ?, ?)",
                        vec![
                            p.id.as_str().into(),
                            series.into(),
                            number.as_str().into(),
                            b.run_id.as_str().into(),
                            seq.into(),
                            (t as i64).into(),
                        ],
                    )?;
                }
            }
            held = self.reserved_for(&b.run_id)?;
        }
        let mut out: Vec<ReservedOutput> = Vec::new();
        for o in &d.outputs {
            let Some(p) = d.parts.get(&o.part_id) else { continue };
            if out.iter().any(|x| x.part_id == p.id) {
                continue;
            }
            let ipn = o.revision_id.as_deref().and_then(|r| p.revision(r)).map_or_else(|| p.current_ipn().to_string(), |r| r.ipn.clone());
            let own = held.iter().filter(|h| h.part_id == p.id);
            out.push(ReservedOutput {
                part_id: p.id.clone(),
                name: p.name.clone(),
                ipn,
                serials: own.clone().filter(|h| h.series == "serial").map(|h| h.number.clone()).collect(),
                lot: own.clone().find(|h| h.series == "lot").map(|h| h.number.clone()),
            });
        }
        reply(&json!({ "outputs": out }), 200)
    }

    /// MAKE-12: what's been taken for a run and is still out (not released by a cancel).
    fn taken_for(&self, run_id: &str) -> Result<Vec<Taken>> {
        self.sql()
            .exec(
                "SELECT id, key, item_id, qty, location_id, label FROM run_takes WHERE run_id = ? AND released IS NULL ORDER BY created_ms, rowid",
                vec![run_id.into()],
            )?
            .to_array()
    }

    /// The next piece number of a piece's lot, counting those given earlier in this posting.
    fn alloc_piece(&self, it: &StockItem, next: &mut BTreeMap<(String, Option<String>), u32>) -> Result<u32> {
        let key = (it.part_id.clone(), it.lot.clone());
        let n = match next.get(&key) {
            Some(p) => *p,
            None => self.next_piece(&it.part_id, it.lot.as_deref())?,
        };
        next.insert(key, n + 1);
        Ok(n)
    }

    /// One pick of a consumed input (MAKE-07/11): the stock operations, and which items were used
    /// how much. `own_pieces`: each blank cut becomes a piece of its own (the lot's next number)
    /// that the run uses, so a canceled run can give it back (MAKE-13).
    #[allow(clippy::too_many_arguments)]
    fn consume_ops(
        &self,
        d: &Derived,
        i: &Input,
        it: &StockItem,
        qty: Option<&str>,
        used_for: UsedFor,
        users: &[Vec<String>],
        sim: &mut PieceSim,
        piece_next: &mut BTreeMap<(String, Option<String>), u32>,
        own_pieces: bool,
    ) -> Result<PickOps> {
        let name = d.parts.get(&i.part_id).map_or(String::new(), |p| p.name.clone());
        let Some(blank) = &i.blank else {
            let Some(q) = qty.and_then(Qty::parse).filter(|q| q.is_positive()) else {
                return Ok(Err((400, format!("{name}: enter how much was used"))));
            };
            return Ok(Ok((
                vec![StockOp::UseUp { item_id: it.id.clone(), qty: q, reason: None, used_for: Some(used_for) }],
                vec![(it.id.clone(), q)],
            )));
        };
        let Some(n) = qty.and_then(Qty::parse).filter(|q| q.is_positive() && q.is_whole()) else {
            return Ok(Err((400, format!("{name}: enter how many blanks are cut from each piece"))));
        };
        let kerf = d.parts.get(&i.part_id).map_or(Qty::ZERO, Part::kerf_mm);
        let code = it.code().unwrap_or_default();
        // RAW-12: the server decides, not the pick panel.
        if self.kept_from(it, users)? {
            let to = it.filed.as_ref().map(|f| self.filing_names(f)).transpose()?.unwrap_or_default().join(" › ");
            return Ok(Err((409, format!("{name}: {code} is reserved for parts in {to}"))));
        }
        let (mut ops, mut used) = (Vec::new(), Vec::new());
        for k in 0..n.micro() / 1_000_000 {
            let Some(step) = sim.cut_one(it, blank, kerf, id()?) else {
                return Ok(Err((400, format!("{name}: {code} gives only {k} of these blanks"))));
            };
            // An offcut split from identical pieces gets the lot's next piece number.
            let piece = match &step.offcut_id {
                Some(_) => Some(self.alloc_piece(it, piece_next)?),
                None => None,
            };
            // The blank as a piece of its own, unless it's all that was left of the piece.
            let kept = if own_pieces && !(step.alone && !step.rest) {
                Some(NewPiece { id: id()?, piece: Some(self.alloc_piece(it, piece_next)?) })
            } else {
                None
            };
            let blank_item = kept.as_ref().map_or_else(|| step.item_id.clone(), |k| k.id.clone());
            ops.push(StockOp::Cut {
                item_id: step.item_id,
                blank: blank.clone(),
                at: Some(step.at),
                kerf,
                offcut_id: step.offcut_id,
                piece,
                scrap_rest: false,
                reason: None,
                used_for: if kept.is_some() { None } else { Some(used_for.clone()) },
                kept: kept.clone(),
            });
            if kept.is_some() {
                ops.push(StockOp::UseUp {
                    item_id: blank_item.clone(),
                    qty: Qty::whole(1),
                    reason: None,
                    used_for: Some(used_for.clone()),
                });
            }
            used.push((blank_item, Qty::whole(1)));
        }
        Ok(Ok((ops, used)))
    }

    /// MAKE-12: take stock for a run before it's done: picked, cut and used now, so it's ready
    /// at the bench and the offcuts can be labeled. Idempotent on `take_id`.
    fn take(&self, settings: &Settings, actor: &str, b: TakeBody) -> Result<Response> {
        let done: Vec<Taken> = self
            .sql()
            .exec("SELECT id, key, item_id, qty, location_id, label FROM run_takes WHERE take_id = ?", vec![b.take_id.as_str().into()])?
            .to_array()?;
        if !done.is_empty() {
            return reply(&json!({ "taken": self.taken_for(&b.run_id)?, "offcuts": [], "replayed": true }), 200);
        }
        if !self
            .sql()
            .exec("SELECT 1 AS x FROM run_posts WHERE run_id = ?", vec![b.run_id.as_str().into()])?
            .to_array::<Value>()?
            .is_empty()
        {
            return fail(409, "this run is complete");
        }
        let d = self.derive(&b.spec, &[])?;
        if !d.problems.is_empty() {
            return fail(409, d.problems.join(" "));
        }
        let users = self.run_users(&d)?;
        let (mut sim, mut piece_next) = (PieceSim::default(), BTreeMap::new());
        let mut ops = Vec::new();
        let mut rows: Vec<Taken> = Vec::new();
        for p in &b.inputs {
            if p.picks.is_empty() {
                continue;
            }
            let Some(i) = d.inputs.iter().find(|i| input_key(i) == p.key) else { return fail(400, "that isn't something this run uses") };
            let name = d.parts.get(&i.part_id).map_or(String::new(), |p| p.name.clone());
            if i.mode != InputMode::Consume || i.via_mix.is_some() {
                return fail(400, format!("{name} is picked when the run is completed"));
            }
            for pk in &p.picks {
                let Some(it) = self.load_item(&pk.item_id)? else { return fail(404, format!("{name}: no such stock item")) };
                if it.part_id != i.part_id || (i.revision_id.is_some() && it.revision_id != i.revision_id) {
                    return fail(400, format!("{name}: that stock item is a different part or revision"));
                }
                let from = it.location_id.clone().unwrap_or_else(|| super::stock::ROOT.to_string());
                match self.consume_ops(
                    &d,
                    i,
                    &it,
                    pk.qty.as_deref(),
                    UsedFor::Run(b.run_id.clone()),
                    &users,
                    &mut sim,
                    &mut piece_next,
                    true,
                )? {
                    Ok((more, used)) => {
                        ops.extend(more);
                        for (item_id, q) in used {
                            rows.push(Taken {
                                id: id()?,
                                key: p.key.clone(),
                                item_id,
                                qty: q.to_string(),
                                location_id: from.clone(),
                                label: String::new(),
                            });
                        }
                    }
                    Err((status, msg)) => return fail(status, msg),
                }
            }
        }
        if ops.is_empty() {
            return fail(400, "pick the stock to take");
        }
        if let Err(r) = self.post(settings, actor, ops, Some(b.run_id.clone()), Some(b.title.chars().take(200).collect()))? {
            return Ok(r);
        }
        let t = now() as i64;
        for r in &mut rows {
            r.label = self.load_item(&r.item_id)?.and_then(|it| it.code()).unwrap_or_default();
            self.sql().exec(
                "INSERT INTO run_takes (id, take_id, run_id, key, item_id, qty, location_id, label, created_ms) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)",
                vec![
                    r.id.as_str().into(),
                    b.take_id.as_str().into(),
                    b.run_id.as_str().into(),
                    r.key.as_str().into(),
                    r.item_id.as_str().into(),
                    r.qty.as_str().into(),
                    r.location_id.as_str().into(),
                    r.label.as_str().into(),
                    t.into(),
                ],
            )?;
        }
        reply(&json!({ "taken": self.taken_for(&b.run_id)?, "offcuts": sim.leftovers(), "replayed": false }), 200)
    }

    /// MAKE-13: a canceled run's stock goes back (or is recorded scrapped). Each line once:
    /// a retry, or a second cancel after un-canceling, finds nothing more to give back.
    fn release(&self, settings: &Settings, actor: &str, b: ReleaseBody) -> Result<Response> {
        let taken = self.taken_for(&b.run_id)?;
        let locs = self.locations()?;
        let mut ops = Vec::new();
        let mut marks: Vec<(String, &str)> = Vec::new();
        for t in &taken {
            let scrap = b.lines.iter().find(|l| l.id == t.id).is_some_and(|l| l.outcome == "scrap");
            if !scrap {
                let to = Some(t.location_id.as_str()).filter(|l| locs.get(*l).is_some_and(|x| !x.inactive)).unwrap_or(super::stock::ROOT);
                ops.push(StockOp::Return {
                    item_id: t.item_id.clone(),
                    qty: Qty::parse(&t.qty).unwrap_or_default(),
                    location_id: to.to_string(),
                    run_id: b.run_id.clone(),
                });
            }
            marks.push((t.id.clone(), if scrap { "scrap" } else { "good" }));
        }
        if !ops.is_empty() {
            if let Err(r) = self.post(settings, actor, ops, Some(b.run_id.clone()), Some(b.title.chars().take(200).collect()))? {
                return Ok(r);
            }
        }
        for (id, how) in &marks {
            self.sql().exec("UPDATE run_takes SET released = ? WHERE id = ?", vec![(*how).into(), id.as_str().into()])?;
        }
        reply(&json!({ "released": marks.len() }), 200)
    }

    fn next_serial(&self, part_id: &str, next: &mut BTreeMap<String, u32>) -> Result<u32> {
        let n = match next.get(part_id) {
            Some(n) => *n,
            None => Series::Serial.parse(&self.next_number(part_id, Series::Serial)?).unwrap_or(1),
        };
        next.insert(part_id.to_string(), n + 1);
        Ok(n)
    }

    /// MAKE-09: how much of each mix one run makes (one level of the outputs' BOMs, plus mixes
    /// declared as process materials).
    fn mix_amounts(&self, d: &Derived) -> BTreeMap<String, Qty> {
        let mut out: BTreeMap<String, Qty> = BTreeMap::new();
        for o in &d.outputs {
            let Some(rev) = d.parts.get(&o.part_id).and_then(|p| o.revision_id.as_deref().and_then(|r| p.revision(r))) else { continue };
            for l in &rev.bom {
                if d.parts.get(&l.child_part_id).is_some_and(|c| c.is_mix) {
                    let q = l.qty.checked_mul(o.qty).unwrap_or_default();
                    let e = out.entry(l.child_part_id.clone()).or_default();
                    *e = e.checked_add(q).unwrap_or(*e);
                }
            }
        }
        out
    }

    /// MAKE-07/08/09/10, INV-02: post a completion. Idempotent on `completion_id`.
    fn post_run(&self, settings: &Settings, actor: &str, b: PostBody) -> Result<Response> {
        #[derive(Deserialize)]
        struct J {
            json: String,
        }
        let done: Vec<J> =
            self.sql().exec("SELECT json FROM run_posts WHERE completion_id = ?", vec![b.completion_id.as_str().into()])?.to_array()?;
        if let Some(j) = done.first() {
            let outcome: MakeOutcome = serde_json::from_str(&j.json)?;
            return reply(&json!({ "outcome": outcome, "replayed": true }), 200);
        }
        let d = self.derive(&b.spec, &[])?;
        if !d.problems.is_empty() {
            return fail(409, d.problems.join(" "));
        }
        let c = &b.completion;
        let t = now();
        let locs = self.location_ids()?;
        let mut ops: Vec<StockOp> = Vec::new();
        let mut made: Vec<String> = Vec::new();
        let mut scrapped: Vec<Scrap> = Vec::new();
        let mut first_serial: Option<String> = None;
        // Each serial item made, with its part and revision, so a fitted part goes into the one
        // whose BOM lists it (not just the first made).
        let mut serial_made: Vec<(String, String, Option<String>)> = Vec::new();
        let mut serial_next: BTreeMap<String, u32> = BTreeMap::new();
        // Numbers reserved when the run started go first, in order.
        let mut held = self.reserved_for(&b.run_id)?;
        let mut take = |part: &str, series: &str| {
            let i = held.iter().position(|h| h.part_id == part && h.series == series)?;
            Some(held.remove(i).number)
        };

        // MAKE-07: what was made (good + scrapped) of each output; more than planned is confirmed.
        let mut made_n: Vec<Qty> = Vec::new();
        for (idx, o) in d.outputs.iter().enumerate() {
            let name = d.parts.get(&o.part_id).map_or(String::new(), |p| p.name.clone());
            let pick = c.outputs.iter().find(|x| x.index == idx);
            let good = match pick.map(|x| Qty::parse(x.good.trim())) {
                None => o.qty,
                Some(Some(g)) if !g.is_negative() => g,
                Some(_) => return fail(400, format!("{name}: the good quantity is a number, 0 or more")),
            };
            let scrap = match pick.and_then(|x| x.scrapped.as_deref()).map(str::trim).filter(|s| !s.is_empty()).map(Qty::parse) {
                None => Qty::ZERO,
                Some(Some(s)) if !s.is_negative() => s,
                Some(_) => return fail(400, format!("{name}: scrapped is a quantity")),
            };
            let n = good.checked_add(scrap).unwrap_or(good);
            if n > o.qty && !c.over_plan {
                return fail(
                    409,
                    format!(
                        "{name}: {n} made, good and scrapped, is more than the {} planned. Check it, and confirm to complete anyway.",
                        o.qty
                    ),
                );
            }
            made_n.push(n);
        }
        let d_in = self.derive(&scaled(&b.spec, &made_n), &[])?;
        if !d_in.problems.is_empty() {
            return fail(409, d_in.problems.join(" "));
        }
        // MAKE-12: what was taken for the run at the start counts as used.
        let taken = self.taken_for(&b.run_id)?;

        // MAKE-09: a batch per mix used.
        let mut batches: Vec<(String, String, Value)> = Vec::new();
        for (mix, mixed) in self.mix_amounts(&d_in) {
            let waste = c.mixes.iter().find(|m| m.part_id == mix).and_then(|m| Qty::parse(&m.waste)).unwrap_or(Qty::ZERO);
            if waste.is_negative() || waste > mixed {
                return fail(400, "waste can't be negative or more than was made");
            }
            let bid = id()?;
            let number = self.next_batch(&mix, batches.iter().filter(|(_, p, _)| p == &mix).count())?;
            let ingredients: Vec<Value> = d_in
                .inputs
                .iter()
                .filter(|i| i.via_mix.as_deref() == Some(mix.as_str()))
                .flat_map(|i| c.inputs.iter().filter(move |p| p.key == input_key(i)).flat_map(|p| p.picks.iter()))
                .map(|p| json!({ "item_id": p.item_id, "qty": p.qty }))
                .collect();
            let rec = json!({
                "id": bid, "number": number, "part_id": mix, "run_id": b.run_id, "mixed": mixed, "waste": waste,
                "used": mixed.checked_sub(waste).unwrap_or_default(), "ingredients": ingredients,
                "measurements": b.measurements.iter().map(|m| json!({ "label": m.label, "value": m.value, "unit": m.unit })).collect::<Vec<_>>(),
                "created_ms": t,
            });
            batches.push((bid, mix, rec));
        }
        let batch_id = batches.first().map(|b| b.0.clone());

        // Outputs (MAKE-07, MAKE-10).
        for (idx, o) in d.outputs.iter().enumerate() {
            let p = &d.parts[&o.part_id];
            let pick = c.outputs.iter().find(|x| x.index == idx);
            let good = match pick {
                Some(x) => Qty::parse(x.good.trim()).unwrap_or_default(),
                None => o.qty,
            };
            let scrap = pick.and_then(|x| x.scrapped.as_deref()).map(str::trim).filter(|s| !s.is_empty());
            if let Some(s) = scrap {
                let s = Qty::parse(s).filter(|q| !q.is_negative()).ok_or_else(|| Error::RustError("bad scrap".into()));
                let Ok(s) = s else { return fail(400, format!("{}: scrapped is a quantity", p.name)) };
                if s.is_positive() {
                    let reason = pick
                        .and_then(|x| x.reason.clone())
                        .map(|r| r.trim().chars().take(2_000).collect::<String>())
                        .filter(|r| !r.is_empty());
                    let Some(reason) = reason else { return fail(400, format!("{}: say why it was scrapped", p.name)) };
                    scrapped.push(Scrap { part_id: p.id.clone(), name: p.name.clone(), qty: s.to_string(), reason });
                }
            }
            if !good.is_positive() {
                continue;
            }
            let loc = pick.map_or(super::stock::ROOT.to_string(), |x| x.location_id.clone());
            if !locs.contains(&loc) {
                return fail(404, "choose where the outputs go");
            }
            let base = StockItem {
                id: String::new(),
                part_id: p.id.clone(),
                revision_id: o.revision_id.clone(),
                tracking: p.tracking,
                qty: good,
                location_id: Some(loc.clone()),
                status: Status::Ok,
                serial: None,
                lot: None,
                installed_in: None,
                unit_price: None,
                expiry: None,
                supplier_lot: None,
                made_by_run: Some(b.run_id.clone()),
                batch_id: batch_id.clone(),
                mass: None,
                supplier: None,
                notes: String::new(),
                photos: vec![],
                created_ms: t,
                size: None,
                piece: None,
                filed: None,
                name: None,
                tare: None,
            };
            match p.tracking {
                Tracking::Serial => {
                    if !good.is_whole() {
                        return fail(400, format!("{}: serial parts are made in whole units", p.name));
                    }
                    for _ in 0..(good.micro() / 1_000_000) {
                        let mut it = base.clone();
                        it.id = id()?;
                        it.qty = Qty::whole(1);
                        it.serial = match take(&p.id, "serial") {
                            Some(sn) => Some(sn),
                            None => Some(Series::Serial.format(self.next_serial(&p.id, &mut serial_next)?)),
                        };
                        first_serial.get_or_insert(it.id.clone());
                        serial_made.push((it.id.clone(), p.id.clone(), o.revision_id.clone()));
                        made.push(it.id.clone());
                        ops.push(StockOp::Add { item: Box::new(it) });
                    }
                }
                Tracking::Lot => {
                    let mut it = base.clone();
                    it.id = id()?;
                    it.lot = match take(&p.id, "lot") {
                        Some(l) => Some(l),
                        None => Some(self.next_number(&p.id, Series::Lot)?),
                    };
                    made.push(it.id.clone());
                    ops.push(StockOp::Add { item: Box::new(it) });
                }
                Tracking::None => {
                    let mut it = base.clone();
                    it.id = id()?;
                    made.push(it.id.clone());
                    ops.push(StockOp::Add { item: Box::new(it) });
                }
            }
        }

        // Inputs: every one needs picks (MAKE-08: no override).
        let mut missing = Vec::new();
        // RAW-10: the cuts, in order across the inputs, and the next piece number per lot.
        let mut sim = PieceSim::default();
        let mut piece_next: BTreeMap<(String, Option<String>), u32> = BTreeMap::new();
        let users = self.run_users(&d)?;
        // MAKE-02: room in each serial item made for the parts its BOM fits into it.
        let mut slots: Vec<(String, String, Qty)> = Vec::new();
        for (item, part, rev) in &serial_made {
            let Some(r) = d.parts.get(part).and_then(|p| rev.as_deref().and_then(|r| p.revision(r))) else { continue };
            for l in r.bom.iter().filter(|l| l.split.is_none()) {
                slots.push((item.clone(), l.child_part_id.clone(), l.qty));
            }
        }
        for i in &d_in.inputs {
            let name = d_in.parts.get(&i.part_id).map_or(String::new(), |p| p.name.clone());
            let picks: Vec<&ItemPick> = c.inputs.iter().filter(|p| p.key == input_key(i)).flat_map(|p| p.picks.iter()).collect();
            if picks.is_empty() {
                // Taken at the start (MAKE-12), or nothing needed after all.
                let got = taken
                    .iter()
                    .filter(|t| t.key == input_key(i))
                    .fold(Qty::ZERO, |a, t| a.checked_add(Qty::parse(&t.qty).unwrap_or_default()).unwrap_or(a));
                if got < i.qty {
                    missing.push(name);
                }
                continue;
            }
            for pk in picks {
                let Some(it) = self.load_item(&pk.item_id)? else { return fail(404, format!("{name}: no such stock item")) };
                if it.part_id != i.part_id || (i.revision_id.is_some() && it.revision_id != i.revision_id) {
                    return fail(400, format!("{name}: that stock item is a different part or revision"));
                }
                match i.mode {
                    InputMode::Consume => {
                        let used_for = match &i.via_mix {
                            Some(m) => UsedFor::Batch(batches.iter().find(|b| &b.1 == m).map(|b| b.0.clone()).unwrap_or_default()),
                            None => UsedFor::Run(b.run_id.clone()),
                        };
                        match self.consume_ops(&d_in, i, &it, pk.qty.as_deref(), used_for, &users, &mut sim, &mut piece_next, false)? {
                            Ok((more, _)) => ops.extend(more),
                            Err((status, msg)) => return fail(status, msg),
                        }
                    }
                    InputMode::Install => {
                        // MAKE-02: into the item made whose BOM lists it, while it has room for
                        // more; else the first serial item made, or the one chosen for a repair.
                        let slot = slots.iter_mut().find(|s| s.1 == it.part_id && s.2.is_positive());
                        let parent = match slot {
                            Some(s) => {
                                s.2 = s.2.checked_sub(Qty::whole(1)).unwrap_or_default();
                                Some(s.0.clone())
                            }
                            None => first_serial.clone().or(c.install_into.clone()),
                        };
                        let Some(parent) = parent else {
                            return fail(400, "choose the serial item the parts are installed into");
                        };
                        ops.push(StockOp::Install { item_id: it.id.clone(), parent_id: parent });
                    }
                    InputMode::Uninstall => {
                        let to = pk.to_location_id.clone().unwrap_or_else(|| super::stock::ROOT.to_string());
                        ops.push(StockOp::Uninstall { item_id: it.id.clone(), to_location_id: to });
                    }
                }
            }
        }
        if !missing.is_empty() {
            return fail(409, format!("Pick the stock used for: {}.", missing.join(", ")));
        }

        let posted = match self.post(settings, actor, ops, Some(b.run_id.clone()), Some(b.title.chars().take(200).collect()))? {
            Ok(p) => p,
            Err(r) => return Ok(r),
        };
        for (bid, mix, rec) in &batches {
            self.sql().exec(
                "INSERT INTO batches (id, part_id, number, run_id, json) VALUES (?, ?, ?, ?, ?)",
                vec![
                    bid.as_str().into(),
                    mix.as_str().into(),
                    rec["number"].as_str().unwrap_or_default().into(),
                    b.run_id.as_str().into(),
                    rec.to_string().into(),
                ],
            )?;
        }
        let outcome = MakeOutcome { ledger_seq: posted.seq, made, scrapped, batch_id, offcuts: sim.leftovers() };
        self.sql().exec(
            "INSERT INTO run_posts (completion_id, run_id, json) VALUES (?, ?, ?)",
            vec![b.completion_id.as_str().into(), b.run_id.as_str().into(), serde_json::to_string(&outcome)?.into()],
        )?;
        reply(&json!({ "outcome": outcome, "replayed": false }), 200)
    }

    fn next_batch(&self, part_id: &str, already: usize) -> Result<String> {
        #[derive(Deserialize)]
        struct N {
            number: String,
        }
        let rows: Vec<N> = self.sql().exec("SELECT number FROM batches WHERE part_id = ?", vec![part_id.into()])?.to_array()?;
        let first = Series::Batch.parse(&Series::Batch.next(rows.iter().map(|r| r.number.as_str()))).unwrap_or(1);
        Ok(Series::Batch.format(first + already as u32))
    }

    fn register(&self, b: RegisterBody) -> Result<Response> {
        self.sql().exec(
            "DELETE FROM proc_refs WHERE procedure_id = ? AND revision_id = ?",
            vec![b.procedure_id.as_str().into(), b.revision_id.as_str().into()],
        )?;
        if let Some(spec) = &b.spec {
            let lists: [(&str, &Vec<MakeLine>); 4] =
                [("output", &spec.outputs), ("material", &spec.materials), ("install", &spec.installs), ("uninstall", &spec.uninstalls)];
            for (role, list) in lists {
                for l in list {
                    self.sql().exec(
                        "INSERT OR IGNORE INTO proc_refs (procedure_id, revision_id, letter, title, part_id, part_rev_id, role) VALUES (?, ?, ?, ?, ?, ?, ?)",
                        vec![
                            b.procedure_id.as_str().into(),
                            b.revision_id.as_str().into(),
                            b.letter.as_str().into(),
                            b.title.chars().take(300).collect::<String>().into(),
                            l.part_id.as_str().into(),
                            l.revision_id.as_deref().map_or(SqlStorageValue::Null, |r| r.into()),
                            role.into(),
                        ],
                    )?;
                }
            }
        }
        reply(&json!({ "ok": true }), 200)
    }

    /// MAKE-03 prompt and TRC-01: locked procedure revisions that make or use a part.
    pub(super) fn procedures_for(&self, part_id: &str) -> Result<Vec<Value>> {
        #[derive(Deserialize, Serialize)]
        struct R {
            procedure_id: String,
            revision_id: String,
            letter: String,
            title: String,
            part_rev_id: Option<String>,
            role: String,
        }
        let rows: Vec<R> = self
            .sql()
            .exec("SELECT procedure_id, revision_id, letter, title, part_rev_id, role FROM proc_refs WHERE part_id = ? ORDER BY title, letter LIMIT 500", vec![part_id.into()])?
            .to_array()?;
        Ok(rows.into_iter().map(|r| json!(r)).collect())
    }

    /// Make routes. `None`: not one of them.
    pub(super) async fn make_route(
        &self,
        req: &mut Request,
        settings: &Settings,
        caller: &Caller,
        segs: &[&str],
        internal: bool,
    ) -> Result<Option<Response>> {
        let method = req.method();
        let r = match (method, segs) {
            (Method::Post, ["make", "derive"]) | (Method::Post, ["internal", "make", "refs"]) => {
                if segs[0] == "internal" && !internal {
                    return Ok(Some(fail(404, "not found")?));
                }
                let b: SpecBody = match req.json().await {
                    Ok(b) => b,
                    Err(e) => return Ok(Some(fail(400, format!("bad declaration: {e}"))?)),
                };
                let d = self.derive(&b.spec, &b.verification_inputs)?;
                reply(&self.derived_view(&d)?, 200)
            }
            (Method::Get, ["parts", pid, "procedures"]) => reply(&json!(self.procedures_for(pid)?), 200),
            (Method::Get, ["parts", pid, "revisions", rid, "build-plan"]) => {
                let url = req.url()?;
                self.build_plan(settings, pid, rid, &url).await
            }
            (Method::Get, ["batches", bid]) => {
                // MAKE-09: a batch record.
                #[derive(Deserialize)]
                struct J {
                    json: String,
                }
                let rows: Vec<J> = self.sql().exec("SELECT json FROM batches WHERE id = ?", vec![(*bid).into()])?.to_array()?;
                match rows.first() {
                    Some(j) => reply(&serde_json::from_str::<Value>(&j.json)?, 200),
                    None => fail(404, "no such batch"),
                }
            }
            (Method::Post, ["internal", "make", rest]) if internal => match *rest {
                // PROC-04: number the workspace's procedures that have none yet.
                "number_procedures" => reply(&json!({ "numbered": self.number_procedures(&settings.workspace_id).await? }), 200),
                // PROC-03, RUN-24: procedures and runs are filed in the current tree.
                "category" => {
                    #[derive(Deserialize)]
                    struct B {
                        id: String,
                    }
                    match req.json::<B>().await {
                        Ok(b) => reply(&json!({ "ok": self.current_tree(settings)?.get(&b.id).is_some() }), 200),
                        Err(e) => fail(400, format!("bad category: {e}")),
                    }
                }
                "plan" => match req.json::<PlanBody>().await {
                    Ok(b) => self.plan(b),
                    Err(e) => fail(400, format!("bad plan: {e}")),
                },
                "post" => match req.json::<PostBody>().await {
                    Ok(b) => self.post_run(settings, &caller.user_id, b),
                    Err(e) => fail(400, format!("bad completion: {e}")),
                },
                "take" => match req.json::<TakeBody>().await {
                    Ok(b) => self.take(settings, &caller.user_id, b),
                    Err(e) => fail(400, format!("bad take: {e}")),
                },
                "release" => match req.json::<ReleaseBody>().await {
                    Ok(b) => self.release(settings, &caller.user_id, b),
                    Err(e) => fail(400, format!("bad release: {e}")),
                },
                "reserve" => match req.json::<ReserveBody>().await {
                    Ok(b) => self.reserve(b),
                    Err(e) => fail(400, format!("bad reservation: {e}")),
                },
                // LBL-07: where a label printed during a run points now.
                "made_item" => {
                    #[derive(Deserialize)]
                    struct B {
                        id: String,
                    }
                    match req.json::<B>().await {
                        Ok(b) => reply(&json!({ "item_id": self.made_item(&b.id)? }), 200),
                        Err(e) => fail(400, format!("bad label: {e}")),
                    }
                }
                "register" => match req.json::<RegisterBody>().await {
                    Ok(b) => self.register(b),
                    Err(e) => fail(400, format!("bad registration: {e}")),
                },
                "exists" => {
                    // LBL-01: a QR code is only issued for a record that exists here.
                    #[derive(Deserialize)]
                    struct Ask {
                        records: Vec<(String, String)>,
                    }
                    match req.json::<Ask>().await {
                        Ok(b) => {
                            let locs = self.location_ids()?;
                            let mut ok = Vec::new();
                            for (kind, id) in b.records.iter().take(300) {
                                let found = match kind.as_str() {
                                    "part" => self.load_part(id)?.is_some(),
                                    "item" => self.load_item(id)?.is_some(),
                                    "location" => locs.contains(id),
                                    "made" => self.made_label(id)?.is_some(),
                                    _ => false,
                                };
                                ok.push(found);
                            }
                            reply(&json!({ "exists": ok }), 200)
                        }
                        Err(e) => fail(400, format!("bad records: {e}")),
                    }
                }
                _ => fail(404, "not found"),
            },
            (_, ["internal", ..]) => fail(404, "not found"),
            _ => return Ok(None),
        };
        r.map(Some)
    }
}

fn location_path(room: &WorkspaceRoom, id: &str) -> Vec<String> {
    room.location_path(id).unwrap_or_default()
}
