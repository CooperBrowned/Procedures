//! Raw material (§30, RAW-01..11): piece sizes, blanks, whether a blank fits a piece, how many
//! it gives, and what a cut leaves. Pure geometry: the Workspace DO calls it for every cut, and the
//! browser calls the same code (through `crates/client`) to draw the cut before it's made.
//!
//! Sizes are millimeters as [`Qty`] (6 decimals, so nanometers); the geometry works in whole
//! nanometers. Plate and sheet outlines are sets of non-overlapping axis-aligned rectangles, so a
//! corner cut leaves one L-shaped piece rather than two.

use super::qty::{Qty, Ratio};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use thiserror::Error;

/// RAW-01: a plate's thickness and a tube's outside diameter and wall match within 0.001 in.
pub const MATCH_TOLERANCE_MM: &str = "0.0254";
const TOL: i128 = 25_400;
/// RAW-10: a piece up to 0.010 in over the blank on a side isn't cut there: on every side, it's
/// preferred stock.
pub const PREFERRED_TOLERANCE_MM: &str = "0.254";
const PREFERRED_TOL: i128 = 254_000;
/// Rectangles in one outline: a piece cut this often is scrap in all but name.
pub const MAX_OUTLINE_RECTS: usize = 64;
/// No size over 100 m.
const MAX_NM: i128 = 100_000 * 1_000_000;
/// Strips a cut leaves thinner than this (0.1 mm) are dust, not stock.
const SLIVER: i128 = 100_000;
/// Yield counts stop here; "1000+" is all anyone needs to know.
pub const MAX_YIELD: u32 = 1000;
/// RAW-04: 1/8 in.
pub const DEFAULT_KERF_MM: &str = "3.175";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Shape {
    Block,
    Plate,
    Sheet,
    Round,
    Tube,
}

impl Shape {
    pub fn name(self) -> &'static str {
        match self {
            Shape::Block => "block",
            Shape::Plate => "plate",
            Shape::Sheet => "sheet",
            Shape::Round => "round",
            Shape::Tube => "tube",
        }
    }
}

/// One rectangle of an outline, in millimeters from the piece's corner.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rect {
    pub x: Qty,
    pub y: Qty,
    pub w: Qty,
    pub h: Qty,
}

/// RAW-01: the size of a piece.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "shape", rename_all = "snake_case")]
pub enum Size {
    Block { l: Qty, w: Qty, h: Qty },
    Plate { t: Qty, outline: Vec<Rect> },
    Sheet { outline: Vec<Rect> },
    Round { l: Qty, d: Qty },
    Tube { l: Qty, od: Qty, wall: Qty },
}

/// RAW-09: the size something needs.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(tag = "shape", rename_all = "snake_case")]
pub enum Blank {
    Block { l: Qty, w: Qty, h: Qty },
    Plate { l: Qty, w: Qty, t: Qty },
    Sheet { l: Qty, w: Qty },
    Round { l: Qty, d: Qty },
    Tube { l: Qty, od: Qty, wall: Qty },
}

/// RAW-05: where a cut goes. Round and tube are cut at an end; a block across one axis
/// (0 length, 1 width, 2 height); plate and sheet at a corner of the outline, `(x, y)` the blank's
/// lower-left corner, `turned` when its length runs along y.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "at", rename_all = "snake_case")]
pub enum CutAt {
    End,
    Axis { axis: u8 },
    Corner { x: Qty, y: Qty, turned: bool },
}

/// What a cut makes: the bit cut off (the blank's slab, red in the drawing) and what's left
/// (green), with the share of the piece's volume that's left, for its price (RAW-06).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Cut {
    pub at: CutAt,
    pub used: Size,
    pub rest: Option<Size>,
    /// What's left over the whole piece, by volume.
    pub rest_share: (i128, i128),
    /// What's cut off over the whole piece, by volume (its price when it's kept, RAW-14).
    pub used_share: (i128, i128),
}

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum RawError {
    #[error("sizes must be more than zero and at most 100 m")]
    BadSize,
    #[error("a tube's wall must be less than half its outside diameter")]
    BadWall,
    #[error("an outline needs 1–{MAX_OUTLINE_RECTS} rectangles that don't overlap")]
    BadOutline,
    #[error("that's a {0} size, and this part is {1}")]
    WrongShape(&'static str, &'static str),
    #[error("the blank doesn't fit this piece")]
    DoesNotFit,
    #[error("the blank can't be cut there")]
    BadCut,
    #[error("the kerf must be 0–25 mm")]
    BadKerf,
}

/// Nanometers.
fn nm(q: Qty) -> i128 {
    q.micro()
}

fn qty(n: i128) -> Qty {
    Qty::from_micro(n)
}

fn size_ok(q: Qty) -> bool {
    (1..=MAX_NM).contains(&nm(q))
}

fn near(a: Qty, b: Qty) -> bool {
    (nm(a) - nm(b)).abs() <= TOL
}

pub fn check_kerf(k: Qty) -> Result<(), RawError> {
    if (0..=25_000_000).contains(&nm(k)) {
        Ok(())
    } else {
        Err(RawError::BadKerf)
    }
}

// ---- Outlines ----------------------------------------------------------------------------------

/// A rectangle in nanometers, `x0 < x1`, `y0 < y1`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct R {
    x0: i128,
    y0: i128,
    x1: i128,
    y1: i128,
}

impl R {
    fn of(r: &Rect) -> R {
        R { x0: nm(r.x), y0: nm(r.y), x1: nm(r.x) + nm(r.w), y1: nm(r.y) + nm(r.h) }
    }
    fn rect(self) -> Rect {
        Rect { x: qty(self.x0), y: qty(self.y0), w: qty(self.x1 - self.x0), h: qty(self.y1 - self.y0) }
    }
    fn w(self) -> i128 {
        self.x1 - self.x0
    }
    fn h(self) -> i128 {
        self.y1 - self.y0
    }
    fn area(self) -> i128 {
        self.w() * self.h()
    }
    fn overlap(self, o: R) -> i128 {
        let w = self.x1.min(o.x1) - self.x0.max(o.x0);
        let h = self.y1.min(o.y1) - self.y0.max(o.y0);
        if w > 0 && h > 0 {
            w * h
        } else {
            0
        }
    }
}

fn rs(outline: &[Rect]) -> Vec<R> {
    outline.iter().map(R::of).collect()
}

fn area(rs: &[R]) -> i128 {
    rs.iter().map(|r| r.area()).sum()
}

fn check_outline(outline: &[Rect]) -> Result<(), RawError> {
    if outline.is_empty() || outline.len() > MAX_OUTLINE_RECTS {
        return Err(RawError::BadOutline);
    }
    let v = rs(outline);
    for (i, r) in v.iter().enumerate() {
        if r.x0 < 0 || r.y0 < 0 || r.w() <= 0 || r.h() <= 0 || r.x1 > MAX_NM || r.y1 > MAX_NM {
            return Err(RawError::BadOutline);
        }
        if v[..i].iter().any(|o| o.overlap(*r) > 0) {
            return Err(RawError::BadOutline);
        }
    }
    Ok(())
}

/// The outline cut into a grid on every edge: which cells are material.
struct Grid {
    xs: Vec<i128>,
    ys: Vec<i128>,
    /// `inside[i][j]`: the cell from `xs[i]` to `xs[i + 1]` and `ys[j]` to `ys[j + 1]`.
    inside: Vec<Vec<bool>>,
}

impl Grid {
    fn new(v: &[R]) -> Grid {
        let xs: Vec<i128> = v.iter().flat_map(|r| [r.x0, r.x1]).collect::<BTreeSet<_>>().into_iter().collect();
        let ys: Vec<i128> = v.iter().flat_map(|r| [r.y0, r.y1]).collect::<BTreeSet<_>>().into_iter().collect();
        let mut inside = vec![vec![false; ys.len().saturating_sub(1)]; xs.len().saturating_sub(1)];
        for (i, col) in inside.iter_mut().enumerate() {
            for (j, cell) in col.iter_mut().enumerate() {
                // Doubled coordinates put the center on whole numbers.
                let (cx, cy) = (xs[i] + xs[i + 1], ys[j] + ys[j + 1]);
                *cell = v.iter().any(|r| 2 * r.x0 < cx && cx < 2 * r.x1 && 2 * r.y0 < cy && cy < 2 * r.y1);
            }
        }
        Grid { xs, ys, inside }
    }

    fn cell(&self, i: isize, j: isize) -> bool {
        i >= 0 && j >= 0 && self.inside.get(i as usize).and_then(|c| c.get(j as usize)).copied().unwrap_or(false)
    }

    /// Every rectangle that is maximal in height for a run of columns: (width, height) pairs. A
    /// `w × h` rectangle fits in the outline exactly when one of these is at least that big
    /// (slid left and down, a fitting rectangle rests on grid lines).
    fn spans(&self) -> Vec<(i128, i128)> {
        let (nx, ny) = (self.inside.len(), self.ys.len().saturating_sub(1));
        let mut out = Vec::new();
        for i in 0..nx {
            let mut full = vec![true; ny];
            for j in i..nx {
                for (k, f) in full.iter_mut().enumerate() {
                    *f = *f && self.inside[j][k];
                }
                let width = self.xs[j + 1] - self.xs[i];
                let mut run = 0;
                for (k, f) in full.iter().enumerate() {
                    if *f {
                        run += self.ys[k + 1] - self.ys[k];
                        out.push((width, run));
                    } else {
                        run = 0;
                    }
                }
            }
        }
        out
    }
}

fn fits_rect(v: &[R], w: i128, h: i128) -> bool {
    Grid::new(v).spans().iter().any(|&(sw, sh)| (sw >= w && sh >= h) || (sw >= h && sh >= w))
}

/// The largest rectangle inside an outline, (length, width) with length the longer.
fn largest(v: &[R]) -> (i128, i128) {
    let best = Grid::new(v).spans().into_iter().max_by_key(|&(w, h)| (w * h, w.max(h))).unwrap_or((0, 0));
    (best.0.max(best.1), best.0.min(best.1))
}

/// Is `c` wholly inside the outline? (Its rectangles don't overlap, so the areas add up.)
fn contains(v: &[R], c: R) -> bool {
    v.iter().map(|r| r.overlap(c)).sum::<i128>() == c.area()
}

/// Take `c` out of the outline, dropping slivers and merging what lines up.
fn subtract(v: &[R], c: R) -> Vec<R> {
    let mut out = Vec::new();
    for &r in v {
        if r.overlap(c) == 0 {
            out.push(r);
            continue;
        }
        let (mx0, mx1) = (r.x0.max(c.x0), r.x1.min(c.x1));
        let parts = [
            R { x0: r.x0, y0: r.y0, x1: c.x0, y1: r.y1 },
            R { x0: c.x1, y0: r.y0, x1: r.x1, y1: r.y1 },
            R { x0: mx0, y0: r.y0, x1: mx1, y1: c.y0 },
            R { x0: mx0, y0: c.y1, x1: mx1, y1: r.y1 },
        ];
        out.extend(parts.into_iter().filter(|p| p.w() >= SLIVER && p.h() >= SLIVER));
    }
    merge(out)
}

/// Join rectangles that share a whole edge, until none do.
fn merge(mut v: Vec<R>) -> Vec<R> {
    loop {
        let mut joined = None;
        'find: for i in 0..v.len() {
            for j in 0..v.len() {
                let (a, b) = (v[i], v[j]);
                if i != j && a.x0 == b.x0 && a.x1 == b.x1 && a.y1 == b.y0 {
                    joined = Some((i, j, R { x0: a.x0, y0: a.y0, x1: a.x1, y1: b.y1 }));
                    break 'find;
                }
                if i != j && a.y0 == b.y0 && a.y1 == b.y1 && a.x1 == b.x0 {
                    joined = Some((i, j, R { x0: a.x0, y0: a.y0, x1: b.x1, y1: a.y1 }));
                    break 'find;
                }
            }
        }
        match joined {
            Some((i, j, r)) => {
                v[i] = r;
                v.remove(j);
            }
            None => break,
        }
    }
    v.sort_by_key(|r| (r.y0, r.x0));
    v
}

/// Corners where a `w × h` rectangle could sit with two sides on the outline's edges, as its
/// lower-left corner.
fn corners(v: &[R], w: i128, h: i128) -> Vec<(i128, i128)> {
    let g = Grid::new(v);
    let mut out = Vec::new();
    for (i, &x) in g.xs.iter().enumerate() {
        for (j, &y) in g.ys.iter().enumerate() {
            let (i, j) = (i as isize, j as isize);
            let (ne, nw, se, sw) = (g.cell(i, j), g.cell(i - 1, j), g.cell(i, j - 1), g.cell(i - 1, j - 1));
            if [ne, nw, se, sw].iter().filter(|b| **b).count() != 1 {
                continue;
            }
            let at = if ne {
                (x, y)
            } else if nw {
                (x - w, y)
            } else if se {
                (x, y - h)
            } else {
                (x - w, y - h)
            };
            if contains(v, R { x0: at.0, y0: at.1, x1: at.0 + w, y1: at.1 + h }) && !out.contains(&at) {
                out.push(at);
            }
        }
    }
    out
}

// ---- Sizes and blanks --------------------------------------------------------------------------

impl Size {
    pub fn shape(&self) -> Shape {
        match self {
            Size::Block { .. } => Shape::Block,
            Size::Plate { .. } => Shape::Plate,
            Size::Sheet { .. } => Shape::Sheet,
            Size::Round { .. } => Shape::Round,
            Size::Tube { .. } => Shape::Tube,
        }
    }

    /// A plate or sheet as bought: one rectangle.
    pub fn outline(l: Qty, w: Qty) -> Vec<Rect> {
        vec![Rect { x: Qty::ZERO, y: Qty::ZERO, w: l, h: w }]
    }

    pub fn validate(&self, shape: Shape) -> Result<(), RawError> {
        if self.shape() != shape {
            return Err(RawError::WrongShape(self.shape().name(), shape.name()));
        }
        let all = |qs: &[Qty]| if qs.iter().all(|q| size_ok(*q)) { Ok(()) } else { Err(RawError::BadSize) };
        match self {
            Size::Block { l, w, h } => all(&[*l, *w, *h]),
            Size::Round { l, d } => all(&[*l, *d]),
            Size::Tube { l, od, wall } => {
                all(&[*l, *od, *wall])?;
                if 2 * nm(*wall) >= nm(*od) {
                    return Err(RawError::BadWall);
                }
                Ok(())
            }
            Size::Plate { t, outline } => {
                all(&[*t])?;
                check_outline(outline)
            }
            Size::Sheet { outline } => check_outline(outline),
        }
    }

    /// Volume in mm³ (for mass; prices go by [`Cut::rest_share`], which is exact).
    pub fn volume_mm3(&self) -> f64 {
        let f = |q: Qty| nm(q) as f64 / 1e6;
        let a = |o: &[Rect]| area(&rs(o)) as f64 / 1e12;
        match self {
            Size::Block { l, w, h } => f(*l) * f(*w) * f(*h),
            Size::Plate { t, outline } => a(outline) * f(*t),
            Size::Sheet { .. } => 0.0,
            Size::Round { l, d } => std::f64::consts::PI / 4.0 * f(*d) * f(*d) * f(*l),
            Size::Tube { l, od, wall } => {
                let id = f(*od) - 2.0 * f(*wall);
                std::f64::consts::PI / 4.0 * (f(*od) * f(*od) - id * id) * f(*l)
            }
        }
    }

    /// Area in mm² (sheets are priced and weighed by area).
    pub fn area_mm2(&self) -> f64 {
        match self {
            Size::Plate { outline, .. } | Size::Sheet { outline } => area(&rs(outline)) as f64 / 1e12,
            _ => 0.0,
        }
    }

    /// RAW-01: does the blank fit this piece?
    pub fn fits(&self, b: &Blank) -> bool {
        match (self, b) {
            (Size::Block { l, w, h }, Blank::Block { l: bl, w: bw, h: bh }) => {
                let mut p = [nm(*l), nm(*w), nm(*h)];
                let mut q = [nm(*bl), nm(*bw), nm(*bh)];
                p.sort_unstable();
                q.sort_unstable();
                p.iter().zip(q).all(|(a, b)| *a >= b)
            }
            (Size::Plate { t, outline }, Blank::Plate { l, w, t: bt }) => near(*t, *bt) && fits_rect(&rs(outline), nm(*l), nm(*w)),
            (Size::Sheet { outline }, Blank::Sheet { l, w }) => fits_rect(&rs(outline), nm(*l), nm(*w)),
            (Size::Round { l, d }, Blank::Round { l: bl, d: bd }) => nm(*d) >= nm(*bd) && nm(*l) >= nm(*bl),
            (Size::Tube { l, od, wall }, Blank::Tube { l: bl, od: bod, wall: bw }) => {
                near(*od, *bod) && near(*wall, *bw) && nm(*l) >= nm(*bl)
            }
            _ => false,
        }
    }

    /// RAW-09: how many blanks this piece gives, cut with `kerf`, and whether that's exact
    /// (false for plate and sheet, a grid estimate).
    pub fn yield_of(&self, b: &Blank, kerf: Qty) -> (u32, bool) {
        if !self.fits(b) {
            return (0, true);
        }
        let k = nm(kerf).max(0);
        let along = |have: i128, need: i128| -> i128 {
            if need <= 0 {
                0
            } else {
                (have + k) / (need + k)
            }
        };
        let cap = |n: i128| n.clamp(0, MAX_YIELD as i128) as u32;
        match (self, b) {
            (Size::Block { l, w, h }, Blank::Block { l: bl, w: bw, h: bh }) => {
                let p = [nm(*l), nm(*w), nm(*h)];
                let q = [nm(*bl), nm(*bw), nm(*bh)];
                let perms = [[0, 1, 2], [0, 2, 1], [1, 0, 2], [1, 2, 0], [2, 0, 1], [2, 1, 0]];
                let best = perms.iter().map(|o| (0..3).map(|i| along(p[i], q[o[i]])).product::<i128>()).max().unwrap_or(0);
                (cap(best), true)
            }
            (Size::Round { l, .. }, Blank::Round { l: bl, .. }) | (Size::Tube { l, .. }, Blank::Tube { l: bl, .. }) => {
                (cap(along(nm(*l), nm(*bl))), true)
            }
            (Size::Plate { outline, .. }, Blank::Plate { l, w, .. }) | (Size::Sheet { outline }, Blank::Sheet { l, w }) => {
                let (bl, bw) = (nm(*l), nm(*w));
                let n: i128 =
                    rs(outline).iter().map(|r| (along(r.w(), bl) * along(r.h(), bw)).max(along(r.w(), bw) * along(r.h(), bl))).sum();
                // Never less than one: it fits, even if across two of the outline's rectangles.
                (cap(n.max(1)), false)
            }
            _ => (0, true),
        }
    }

    /// RAW-10: how many sides of this piece are cut to make one blank, turned the way that needs
    /// fewest, or None if it doesn't fit. A side at most 0.010 in over isn't cut, so zero means
    /// the piece already is the blank's size: **preferred** stock. A 1 × 2 × 13 bar for a 1 × 2 × 4 blank needs one; a
    /// 3 × 3 × 10 block needs three. A thickness, OD or wall that must match is never cut.
    pub fn cuts_per_blank(&self, b: &Blank) -> Option<u32> {
        if !self.fits(b) {
            return None;
        }
        let over = |have: i128, need: i128| u32::from(have > need + PREFERRED_TOL);
        let n = match (self, b) {
            (Size::Block { l, w, h }, Blank::Block { l: bl, w: bw, h: bh }) => {
                let p = [nm(*l), nm(*w), nm(*h)];
                let q = [nm(*bl), nm(*bw), nm(*bh)];
                let perms = [[0, 1, 2], [0, 2, 1], [1, 0, 2], [1, 2, 0], [2, 0, 1], [2, 1, 0]];
                perms.iter().filter(|o| (0..3).all(|i| p[i] >= q[o[i]])).map(|o| (0..3).map(|i| over(p[i], q[o[i]])).sum()).min()?
            }
            (Size::Round { l, d }, Blank::Round { l: bl, d: bd }) => over(nm(*l), nm(*bl)) + over(nm(*d), nm(*bd)),
            (Size::Tube { l, .. }, Blank::Tube { l: bl, .. }) => over(nm(*l), nm(*bl)),
            (Size::Plate { outline, .. }, Blank::Plate { l, w, .. }) | (Size::Sheet { outline }, Blank::Sheet { l, w }) => {
                let v = rs(outline);
                let (bl, bw) = (nm(*l), nm(*w));
                match v.as_slice() {
                    [r] => [(bl, bw), (bw, bl)]
                        .iter()
                        .filter(|(x, y)| r.w() >= *x && r.h() >= *y)
                        .map(|(x, y)| over(r.w(), *x) + over(r.h(), *y))
                        .min()?,
                    // An L-shaped (or more) piece is cut on both sides.
                    _ => 2,
                }
            }
            _ => return None,
        };
        Some(n)
    }

    /// The largest rectangle in a plate or sheet outline, (length, width) in mm.
    pub fn largest_rect(&self) -> Option<(Qty, Qty)> {
        match self {
            Size::Plate { outline, .. } | Size::Sheet { outline } => {
                let (a, b) = largest(&rs(outline));
                Some((qty(a), qty(b)))
            }
            _ => None,
        }
    }

    /// RAW-05: where the blank can be cut, best first: for a block each axis it can be cut
    /// across (the longest first); for plate and sheet each corner it fits, the one leaving the
    /// largest rectangle first.
    pub fn cuts(&self, b: &Blank, kerf: Qty) -> Vec<Cut> {
        if !self.fits(b) {
            return vec![];
        }
        let mut ats = match (self, b) {
            (Size::Round { .. }, _) | (Size::Tube { .. }, _) => vec![CutAt::End],
            (Size::Block { l, w, h }, _) => {
                let p = [nm(*l), nm(*w), nm(*h)];
                let mut axes: Vec<u8> = vec![0, 1, 2];
                axes.sort_by_key(|&a| std::cmp::Reverse(p[a as usize]));
                axes.into_iter().map(|axis| CutAt::Axis { axis }).collect()
            }
            (Size::Plate { outline, .. }, Blank::Plate { l, w, .. }) | (Size::Sheet { outline }, Blank::Sheet { l, w }) => {
                let v = rs(outline);
                let mut out = Vec::new();
                for turned in [false, true] {
                    if turned && l == w {
                        continue;
                    }
                    let (cw, ch) = if turned { (nm(*w), nm(*l)) } else { (nm(*l), nm(*w)) };
                    for (x, y) in corners(&v, cw, ch) {
                        out.push(CutAt::Corner { x: qty(x), y: qty(y), turned });
                    }
                }
                out
            }
            _ => vec![],
        };
        ats.dedup();
        let mut cuts: Vec<Cut> = ats.into_iter().filter_map(|at| self.cut(b, &at, kerf).ok()).collect();
        // A block "cut" that takes all of it is only worth offering when nothing else will do.
        if cuts.iter().any(|c| c.rest.is_some()) {
            cuts.retain(|c| c.rest.is_some() || !matches!(c.at, CutAt::Axis { .. }));
        }
        if matches!(self, Size::Plate { .. } | Size::Sheet { .. }) {
            let left = |c: &Cut| c.rest.as_ref().and_then(Size::largest_rect).map_or(0, |(a, b)| nm(a) * nm(b));
            cuts.sort_by_key(|c| std::cmp::Reverse(left(c)));
        }
        cuts
    }

    /// RAW-05: cut `b` from this piece at `at`, with `kerf`.
    pub fn cut(&self, b: &Blank, at: &CutAt, kerf: Qty) -> Result<Cut, RawError> {
        check_kerf(kerf)?;
        if !self.fits(b) {
            return Err(RawError::DoesNotFit);
        }
        let k = nm(kerf);
        let left = |have: i128, need: i128| -> Option<i128> { Some(have - need - k).filter(|r| *r >= SLIVER) };
        let share = |rest: i128, all: i128| Ratio::new(rest.max(0), all).filter(|_| all > 0).map_or((0, 1), |r| (r.num(), r.den()));
        match (self, b, at) {
            (Size::Round { l, d }, Blank::Round { l: bl, .. }, CutAt::End) => {
                let rest = left(nm(*l), nm(*bl));
                Ok(Cut {
                    at: at.clone(),
                    used: Size::Round { l: *bl, d: *d },
                    rest: rest.map(|r| Size::Round { l: qty(r), d: *d }),
                    rest_share: share(rest.unwrap_or(0), nm(*l)),
                    used_share: share(nm(*bl), nm(*l)),
                })
            }
            (Size::Tube { l, od, wall }, Blank::Tube { l: bl, .. }, CutAt::End) => {
                let rest = left(nm(*l), nm(*bl));
                Ok(Cut {
                    at: at.clone(),
                    used: Size::Tube { l: *bl, od: *od, wall: *wall },
                    rest: rest.map(|r| Size::Tube { l: qty(r), od: *od, wall: *wall }),
                    rest_share: share(rest.unwrap_or(0), nm(*l)),
                    used_share: share(nm(*bl), nm(*l)),
                })
            }
            (Size::Block { l, w, h }, Blank::Block { l: bl, w: bw, h: bh }, CutAt::Axis { axis }) => {
                let a = *axis as usize;
                if a > 2 {
                    return Err(RawError::BadCut);
                }
                let p = [nm(*l), nm(*w), nm(*h)];
                let q = [nm(*bl), nm(*bw), nm(*bh)];
                let others: Vec<usize> = (0..3).filter(|i| *i != a).collect();
                // The thinnest slab across `a` whose face holds the blank's other two sizes.
                let slab = (0..3)
                    .filter(|&i| {
                        let rest: Vec<i128> = (0..3).filter(|j| *j != i).map(|j| q[j]).collect();
                        q[i] <= p[a]
                            && ((rest[0] <= p[others[0]] && rest[1] <= p[others[1]])
                                || (rest[1] <= p[others[0]] && rest[0] <= p[others[1]]))
                    })
                    .map(|i| q[i])
                    .min()
                    .ok_or(RawError::BadCut)?;
                let with = |n: i128| {
                    let mut d = p;
                    d[a] = n;
                    Size::Block { l: qty(d[0]), w: qty(d[1]), h: qty(d[2]) }
                };
                let rest = left(p[a], slab);
                Ok(Cut {
                    at: at.clone(),
                    used: with(slab),
                    rest: rest.map(with),
                    rest_share: share(rest.unwrap_or(0), p[a]),
                    used_share: share(slab, p[a]),
                })
            }
            (
                Size::Plate { outline, .. } | Size::Sheet { outline },
                Blank::Plate { l, w, .. } | Blank::Sheet { l, w },
                CutAt::Corner { x, y, turned },
            ) => {
                let v = rs(outline);
                let (cw, ch) = if *turned { (nm(*w), nm(*l)) } else { (nm(*l), nm(*w)) };
                let c = R { x0: nm(*x), y0: nm(*y), x1: nm(*x) + cw, y1: nm(*y) + ch };
                if !contains(&v, c) {
                    return Err(RawError::BadCut);
                }
                let rest = subtract(&v, R { x0: c.x0 - k, y0: c.y0 - k, x1: c.x1 + k, y1: c.y1 + k });
                let outline_of = |v: Vec<R>| v.into_iter().map(R::rect).collect::<Vec<_>>();
                let piece = |o: Vec<Rect>| match self {
                    Size::Plate { t, .. } => Size::Plate { t: *t, outline: o },
                    _ => Size::Sheet { outline: o },
                };
                let rest_area = area(&rest);
                Ok(Cut {
                    at: at.clone(),
                    used: piece(vec![c.rect()]),
                    rest: (!rest.is_empty() && rest.len() <= MAX_OUTLINE_RECTS).then(|| piece(outline_of(rest))),
                    rest_share: share(rest_area, area(&v)),
                    used_share: share(cw * ch, area(&v)),
                })
            }
            _ => Err(RawError::BadCut),
        }
    }
}

impl Blank {
    pub fn shape(&self) -> Shape {
        match self {
            Blank::Block { .. } => Shape::Block,
            Blank::Plate { .. } => Shape::Plate,
            Blank::Sheet { .. } => Shape::Sheet,
            Blank::Round { .. } => Shape::Round,
            Blank::Tube { .. } => Shape::Tube,
        }
    }

    pub fn validate(&self, shape: Shape) -> Result<(), RawError> {
        if self.shape() != shape {
            return Err(RawError::WrongShape(self.shape().name(), shape.name()));
        }
        let qs: Vec<Qty> = match self {
            Blank::Block { l, w, h } => vec![*l, *w, *h],
            Blank::Plate { l, w, t } => vec![*l, *w, *t],
            Blank::Sheet { l, w } => vec![*l, *w],
            Blank::Round { l, d } => vec![*l, *d],
            Blank::Tube { l, od, wall } => vec![*l, *od, *wall],
        };
        if !qs.iter().all(|q| size_ok(*q)) {
            return Err(RawError::BadSize);
        }
        if let Blank::Tube { od, wall, .. } = self {
            if 2 * nm(*wall) >= nm(*od) {
                return Err(RawError::BadWall);
            }
        }
        Ok(())
    }

    /// Volume in mm³ (a blank's mass and estimated cost, RAW-04).
    pub fn volume_mm3(&self) -> f64 {
        match self {
            Blank::Block { l, w, h } => Size::Block { l: *l, w: *w, h: *h }.volume_mm3(),
            Blank::Plate { l, w, t } => Size::Plate { t: *t, outline: Size::outline(*l, *w) }.volume_mm3(),
            Blank::Sheet { .. } => 0.0,
            Blank::Round { l, d } => Size::Round { l: *l, d: *d }.volume_mm3(),
            Blank::Tube { l, od, wall } => Size::Tube { l: *l, od: *od, wall: *wall }.volume_mm3(),
        }
    }
}

/// A piece's price after a cut keeps its share (RAW-06).
pub fn share_of(price: Qty, share: (i128, i128)) -> Qty {
    Ratio::new(share.0, share.1.max(1)).and_then(|r| price.as_ratio().checked_mul(r)).and_then(Ratio::to_qty).unwrap_or(Qty::ZERO)
}

/// RAW-04: grams, from a density in g/cm³ (or, for sheet, an areal density in g/m²).
fn grams(volume_mm3: f64, area_mm2: f64, density: Option<Qty>, areal_density: Option<Qty>, sheet: bool) -> Option<Qty> {
    let g =
        if sheet { area_mm2 / 1e6 * (areal_density?.micro() as f64 / 1e6) } else { volume_mm3 / 1000.0 * (density?.micro() as f64 / 1e6) };
    Qty::parse(&format!("{g:.3}"))
}

impl Size {
    pub fn mass(&self, density: Option<Qty>, areal_density: Option<Qty>) -> Option<Qty> {
        grams(self.volume_mm3(), self.area_mm2(), density, areal_density, self.shape() == Shape::Sheet)
    }
}

impl Blank {
    pub fn mass(&self, density: Option<Qty>, areal_density: Option<Qty>) -> Option<Qty> {
        let area = match self {
            Blank::Sheet { l, w } | Blank::Plate { l, w, .. } => nm(*l) as f64 * nm(*w) as f64 / 1e12,
            _ => 0.0,
        };
        grams(self.volume_mm3(), area, density, areal_density, self.shape() == Shape::Sheet)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn raw_10_cuts_per_blank_ranks_pieces_and_zero_is_preferred() {
        let q = |s: &str| Qty::parse(s).unwrap();
        let inch = |n: &str| Qty::from_micro(n.parse::<i128>().unwrap() * 25_400_000);
        let blank = Blank::Block { l: inch("1"), w: inch("2"), h: inch("4") };
        let block = |l: &str, w: &str, h: &str| Size::Block { l: inch(l), w: inch(w), h: inch(h) };
        assert_eq!(block("4", "1", "2").cuts_per_blank(&blank), Some(0), "the same size, turned");
        assert_eq!(block("1", "2", "13").cuts_per_blank(&blank), Some(1));
        assert_eq!(block("1", "3", "13").cuts_per_blank(&blank), Some(2));
        assert_eq!(block("3", "3", "10").cuts_per_blank(&blank), Some(3));
        assert_eq!(block("1", "1", "13").cuts_per_blank(&blank), None);
        // Up to 0.010 in over is the same size; more is a cut. Under doesn't fit.
        assert_eq!(Size::Block { l: q("25.6286"), w: inch("2"), h: inch("4") }.cuts_per_blank(&blank), Some(0), "0.009 in over");
        assert_eq!(Size::Block { l: q("25.654"), w: inch("2"), h: inch("4") }.cuts_per_blank(&blank), Some(0), "0.010 in over");
        assert_eq!(Size::Block { l: q("25.6794"), w: inch("2"), h: inch("4") }.cuts_per_blank(&blank), Some(1), "0.011 in over");
        assert_eq!(Size::Block { l: q("25.3746"), w: inch("2"), h: inch("4") }.cuts_per_blank(&blank), None, "0.001 in under");
        let rod = Blank::Round { l: q("100"), d: q("25") };
        assert_eq!(Size::Round { l: q("100"), d: q("25") }.cuts_per_blank(&rod), Some(0));
        assert_eq!(Size::Round { l: q("900"), d: q("25") }.cuts_per_blank(&rod), Some(1));
        assert_eq!(Size::Round { l: q("900"), d: q("25.4") }.cuts_per_blank(&rod), Some(2), "cut to length and turned down");
        let sheet = Blank::Sheet { l: q("100"), w: q("50") };
        assert_eq!(Size::Sheet { outline: Size::outline(q("50"), q("100")) }.cuts_per_blank(&sheet), Some(0));
        assert_eq!(Size::Sheet { outline: Size::outline(q("300"), q("50")) }.cuts_per_blank(&sheet), Some(1));
        assert_eq!(Size::Sheet { outline: Size::outline(q("300"), q("200")) }.cuts_per_blank(&sheet), Some(2));
    }

    fn q(s: &str) -> Qty {
        Qty::parse(s).unwrap()
    }
    fn plate(l: &str, w: &str, t: &str) -> Size {
        Size::Plate { t: q(t), outline: Size::outline(q(l), q(w)) }
    }
    fn sheet(l: &str, w: &str) -> Size {
        Size::Sheet { outline: Size::outline(q(l), q(w)) }
    }
    const KERF: &str = "3.175";

    #[test]
    fn raw_01_fit_per_shape() {
        let block = Size::Block { l: q("101.6"), w: q("50.8"), h: q("25.4") };
        assert!(block.fits(&Blank::Block { l: q("25"), w: q("100"), h: q("50") }), "turned any way");
        assert!(!block.fits(&Blank::Block { l: q("30"), w: q("30"), h: q("30") }));
        // Plate: exact thickness, 1/4 in is not 6 mm; the measured 0.248 in is.
        let p = plate("300", "200", "6.35");
        assert!(p.fits(&Blank::Plate { l: q("150"), w: q("250"), t: q("6.35") }), "turned flat");
        assert!(!p.fits(&Blank::Plate { l: q("150"), w: q("100"), t: q("6") }));
        assert!(p.fits(&Blank::Plate { l: q("150"), w: q("100"), t: q("6.3246") }));
        assert!(!p.fits(&Blank::Plate { l: q("301"), w: q("10"), t: q("6.35") }));
        let rod = Size::Round { l: q("1000"), d: q("25.4") };
        assert!(rod.fits(&Blank::Round { l: q("100"), d: q("20") }), "turned down");
        assert!(!rod.fits(&Blank::Round { l: q("100"), d: q("30") }));
        let tube = Size::Tube { l: q("1000"), od: q("25.4"), wall: q("1.651") };
        assert!(tube.fits(&Blank::Tube { l: q("500"), od: q("25.4"), wall: q("1.651") }));
        assert!(!tube.fits(&Blank::Tube { l: q("500"), od: q("25"), wall: q("1.651") }), "OD is exact");
        assert!(!tube.fits(&Blank::Tube { l: q("500"), od: q("25.4"), wall: q("2.1") }), "wall is exact");
        assert!(!tube.fits(&Blank::Round { l: q("500"), d: q("20") }), "other shapes never fit");
    }

    #[test]
    fn raw_01_sizes_validate() {
        assert!(Size::Round { l: q("10"), d: q("0") }.validate(Shape::Round).is_err());
        assert_eq!(Size::Tube { l: q("10"), od: q("10"), wall: q("5") }.validate(Shape::Tube), Err(RawError::BadWall));
        assert_eq!(plate("1", "1", "1").validate(Shape::Sheet), Err(RawError::WrongShape("plate", "sheet")));
        let overlapping = Size::Sheet {
            outline: vec![Rect { x: q("0"), y: q("0"), w: q("10"), h: q("10") }, Rect { x: q("5"), y: q("5"), w: q("10"), h: q("10") }],
        };
        assert_eq!(overlapping.validate(Shape::Sheet), Err(RawError::BadOutline));
        assert!(Size::Block { l: q("100001"), w: q("1"), h: q("1") }.validate(Shape::Block).is_err());
        assert!(Blank::Tube { l: q("1"), od: q("4"), wall: q("2") }.validate(Shape::Tube).is_err());
        // The JSON a client sends.
        let s: Size = serde_json::from_str(r#"{"shape":"round","l":"914.4","d":"25.4"}"#).unwrap();
        assert_eq!(s, Size::Round { l: q("914.4"), d: q("25.4") });
    }

    #[test]
    fn raw_09_yield_with_kerf() {
        // 36 in of rod in 4 in blanks with a 1/8 in kerf: 8, not 9.
        let rod = Size::Round { l: q("914.4"), d: q("25.4") };
        assert_eq!(rod.yield_of(&Blank::Round { l: q("101.6"), d: q("25.4") }, q(KERF)), (8, true));
        // Exactly as long as the blank: one, no kerf needed.
        assert_eq!(rod.yield_of(&Blank::Round { l: q("914.4"), d: q("25") }, q(KERF)), (1, true));
        assert_eq!(rod.yield_of(&Blank::Round { l: q("1000"), d: q("25") }, q(KERF)), (0, true));
        // A block: the best grid over its turnings.
        let block = Size::Block { l: q("100"), w: q("60"), h: q("10") };
        assert_eq!(block.yield_of(&Blank::Block { l: q("10"), w: q("28"), h: q("48") }, q("2")), (4, true));
        // Plate: about (a grid in each rectangle of the outline).
        assert_eq!(plate("1000", "500", "6.35").yield_of(&Blank::Plate { l: q("240"), w: q("240"), t: q("6.35") }, q(KERF)), (8, false));
    }

    #[test]
    fn raw_05_bar_and_block_cuts() {
        let rod = Size::Round { l: q("914.4"), d: q("25.4") };
        let b = Blank::Round { l: q("101.6"), d: q("20") };
        let c = rod.cut(&b, &CutAt::End, q(KERF)).unwrap();
        assert_eq!(c.used, Size::Round { l: q("101.6"), d: q("25.4") });
        assert_eq!(c.rest, Some(Size::Round { l: q("809.625"), d: q("25.4") }));
        assert_eq!(share_of(q("36"), c.rest_share), q("31.875"));
        // The last bit: nothing left.
        let short = Size::Round { l: q("103"), d: q("25.4") };
        assert_eq!(short.cut(&b, &CutAt::End, q(KERF)).unwrap().rest, None);
        assert_eq!(rod.cut(&Blank::Round { l: q("10"), d: q("30") }, &CutAt::End, q(KERF)), Err(RawError::DoesNotFit));

        // A 1 × 2 × 24 in bar, a 1 × 2 × 4 in blank: across the length, the cross-section kept.
        let bar = Size::Block { l: q("609.6"), w: q("50.8"), h: q("25.4") };
        let blank = Blank::Block { l: q("25.4"), w: q("50.8"), h: q("101.6") };
        let cuts = bar.cuts(&blank, q(KERF));
        assert_eq!(cuts[0].at, CutAt::Axis { axis: 0 }, "the longest axis first");
        assert_eq!(cuts[0].used, Size::Block { l: q("101.6"), w: q("50.8"), h: q("25.4") });
        assert_eq!(cuts[0].rest, Some(Size::Block { l: q("504.825"), w: q("50.8"), h: q("25.4") }));
        // Across the height the slab is the whole bar: offered only when nothing else would do.
        assert_eq!(bar.cut(&blank, &CutAt::Axis { axis: 2 }, q(KERF)).unwrap().rest, None);
        assert_eq!(cuts.len(), 1);
        assert!(bar.cut(&blank, &CutAt::Axis { axis: 7 }, q(KERF)).is_err());
    }

    #[test]
    fn raw_05_plate_corner_cut_leaves_one_l_shaped_piece() {
        // 2 × 2 m of carbon, a 1 × 1 m square from a corner: no longer fits 1.2 × 1.2 m.
        let cf = sheet("2000", "2000");
        let sq = Blank::Sheet { l: q("1000"), w: q("1000") };
        let big = Blank::Sheet { l: q("1200"), w: q("1200") };
        assert!(cf.fits(&big));
        let cuts = cf.cuts(&sq, q("0"));
        assert_eq!(cuts.len(), 4, "one per corner (a square turned is the same)");
        let rest = cuts[0].rest.clone().unwrap();
        assert!(!rest.fits(&big));
        assert!(rest.fits(&Blank::Sheet { l: q("2000"), w: q("1000") }), "an L keeps the long side");
        assert_eq!(rest.largest_rect(), Some((q("2000"), q("1000"))));
        let Size::Sheet { outline } = &rest else { panic!() };
        assert_eq!(outline.len(), 2);
        assert_eq!(cuts[0].rest_share, (3, 4));

        // A rectangle with a kerf, and the corner leaving the most first.
        let p = plate("600", "300", "6.35");
        let blank = Blank::Plate { l: q("200"), w: q("300"), t: q("6.35") };
        let cuts = p.cuts(&blank, q(KERF));
        let first = &cuts[0];
        assert_eq!(first.rest.as_ref().unwrap().largest_rect(), Some((q("396.825"), q("300"))));
        // A cut in the middle of an edge, or off the piece, is refused.
        assert_eq!(p.cut(&blank, &CutAt::Corner { x: q("500"), y: q("0"), turned: false }, q(KERF)), Err(RawError::BadCut));
        // Cut twice: the second cut leaves a smaller L still in one piece.
        let after = p.cuts(&Blank::Plate { l: q("100"), w: q("100"), t: q("6.35") }, q(KERF))[0].rest.clone().unwrap();
        let again = after.cuts(&Blank::Plate { l: q("100"), w: q("100"), t: q("6.35") }, q(KERF));
        assert!(!again.is_empty());
        assert!(again[0].rest.as_ref().unwrap().validate(Shape::Plate).is_ok());
    }

    #[test]
    fn raw_04_mass() {
        // 1 × 1 × 1 in of 6061 at 2.70 g/cm³ = 44.245 g.
        let b = Size::Block { l: q("25.4"), w: q("25.4"), h: q("25.4") };
        assert_eq!(b.mass(Some(q("2.7")), None), Some(q("44.245")));
        assert_eq!(b.mass(None, None), None);
        assert_eq!(sheet("1000", "500").mass(None, Some(q("200"))), Some(q("100")));
    }
}
