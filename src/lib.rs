//! Count occupancy cell-index changes after NVFP4 decode-plus-origin.
//!
//! `occupancy-tile` reads exact positions. `origin-tile` reports max error
//! and dyadic miss. This crate counts rows whose reconstructed cell index
//! differs from the exact cell index, and reconstructed rows outside the
//! named grid.
//!
//! Every count names origin, layout, and whether the cell rule is unclamped
//! or occupancy-tile.
//!
//! ```
//! use cell_shift::{count_shifts, CellRule};
//!
//! let exact = [(10.0, 10.0)];
//! let recon = [(10.0, 10.0)];
//! let count = count_shifts(&exact, &recon, CellRule::Unclamped).unwrap();
//! assert_eq!(count.cell_index_changed, 0);
//! ```

#![forbid(unsafe_code)]

mod nvfp4;
mod sha256;

use std::fmt;
use std::fs;
use std::path::Path;

/// Observe tape SHA-256 used by the sitting rematch.
pub const OBSERVE_SHA256: &str =
    "02d13650a3bd5393a560970db3747b5033c93e7f68f4d7814ba8eae5650e4008";
/// Records on the observe tape.
pub const TAPE_RECORDS: usize = 20736;
/// Bytes per observe record.
pub const RECORD_BYTES: usize = 40;
/// Fine grid side.
pub const FINE_SIDE: i64 = 128;
/// World units on one fine cell side.
pub const CELL_SIDE: f64 = 256.0;
/// Fixed-point scale: `round(x * 65536)`.
pub const FIXED_SCALE: f64 = 65536.0;

/// Named origin used before NVFP4 pack.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Origin {
    /// `floor(coord / 256) * 256`.
    CellCorner,
    /// `floor(coord / 256) * 256 + 128`.
    CellCenter,
}

impl Origin {
    /// Stable name written into a count.
    pub fn as_str(self) -> &'static str {
        match self {
            Origin::CellCorner => "cell-corner",
            Origin::CellCenter => "cell-center",
        }
    }

    fn of(self, v: f64) -> f64 {
        let corner = (v / CELL_SIDE).floor() * CELL_SIDE;
        match self {
            Origin::CellCorner => corner,
            Origin::CellCenter => corner + 128.0,
        }
    }
}

/// Named pack layout.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layout {
    /// `x` then `y` as f32 of `(coord - origin)`, pad to a multiple of 16.
    Flat,
    /// Per record: origin-relative `x`, `y`, then raw `vx`, `vy`.
    Mixed,
}

impl Layout {
    /// Stable name written into a count.
    pub fn as_str(self) -> &'static str {
        match self {
            Layout::Flat => "Flat",
            Layout::Mixed => "Mixed",
        }
    }
}

/// Named cell-index rule.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CellRule {
    /// `xf = round(coord * 65536) as i64`; `cx = xf >> 24`. No clamp.
    Unclamped,
    /// `xf = round(x * 65536)`; if `xf < 0` then cell 0; else `cx = min(xf >> 24, 127)`.
    OccupancyTile,
}

impl CellRule {
    /// Stable name written into a count.
    pub fn as_str(self) -> &'static str {
        match self {
            CellRule::Unclamped => "unclamped",
            CellRule::OccupancyTile => "occupancy-tile",
        }
    }
}

/// One observe record. Only `x` and `y` enter a position pack.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rec {
    pub x: f64,
    pub y: f64,
    pub vx: f64,
    pub vy: f64,
}

/// Named shift count. Origin, layout, and cell rule stay on the record.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShiftCount {
    pub origin: Origin,
    pub layout: Layout,
    pub rule: CellRule,
    pub rows: usize,
    pub cell_index_changed: usize,
    pub out_of_grid: usize,
}

/// Refusal from a tape load or a shift count.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ShiftError {
    TapeIo { path: String },
    TapeLength { bytes: usize },
    TapeDigest { got: String },
    LengthMismatch { exact: usize, reconstructed: usize },
    Empty,
    NonFinite,
    Pack(&'static str),
}

impl fmt::Display for ShiftError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ShiftError::TapeIo { path } => write!(f, "could not read observe tape {path}"),
            ShiftError::TapeLength { bytes } => write!(f, "observe tape length {bytes}"),
            ShiftError::TapeDigest { got } => write!(f, "observe tape digest {got}"),
            ShiftError::LengthMismatch {
                exact,
                reconstructed,
            } => write!(
                f,
                "exact rows {exact} reconstructed rows {reconstructed}"
            ),
            ShiftError::Empty => write!(f, "no rows"),
            ShiftError::NonFinite => write!(f, "non-finite coordinate"),
            ShiftError::Pack(msg) => write!(f, "pack refused: {msg}"),
        }
    }
}

impl std::error::Error for ShiftError {}

/// Unclamped cell index: `xf = round(coord * 65536) as i64`; `cx = xf >> 24`.
pub fn cell_index_unclamped(v: f64) -> i64 {
    let xf = (v * FIXED_SCALE).round() as i64;
    xf >> 24
}

/// Occupancy-tile cell index.
///
/// `xf = round(x * 65536)`. If `xf < 0` then cell 0. Else `cx = min(xf >> 24, 127)`.
pub fn cell_index_occupancy(v: f64) -> i64 {
    let xf = (v * FIXED_SCALE).round() as i64;
    if xf < 0 {
        0
    } else {
        (xf >> 24).min(FINE_SIDE - 1)
    }
}

fn axis_index(rule: CellRule, v: f64) -> i64 {
    match rule {
        CellRule::Unclamped => cell_index_unclamped(v),
        CellRule::OccupancyTile => cell_index_occupancy(v),
    }
}

fn reconstructed_out_of_grid(x: f64, y: f64) -> bool {
    let ux = cell_index_unclamped(x);
    let uy = cell_index_unclamped(y);
    ux < 0 || uy < 0 || ux >= FINE_SIDE || uy >= FINE_SIDE
}

/// Count rows whose named cell index differs, and reconstructed rows whose
/// unclamped index left `0..127`.
pub fn count_shifts(
    exact: &[(f64, f64)],
    reconstructed: &[(f64, f64)],
    rule: CellRule,
) -> Result<ShiftCount, ShiftError> {
    count_shifts_named(
        exact,
        reconstructed,
        Origin::CellCorner,
        Layout::Flat,
        rule,
    )
}

/// Count with named origin and layout on the record.
pub fn count_shifts_named(
    exact: &[(f64, f64)],
    reconstructed: &[(f64, f64)],
    origin: Origin,
    layout: Layout,
    rule: CellRule,
) -> Result<ShiftCount, ShiftError> {
    if exact.is_empty() {
        return Err(ShiftError::Empty);
    }
    if exact.len() != reconstructed.len() {
        return Err(ShiftError::LengthMismatch {
            exact: exact.len(),
            reconstructed: reconstructed.len(),
        });
    }
    let mut cell_index_changed = 0usize;
    let mut out_of_grid = 0usize;
    for (src, rec) in exact.iter().zip(reconstructed.iter()) {
        if !src.0.is_finite() || !src.1.is_finite() || !rec.0.is_finite() || !rec.1.is_finite() {
            return Err(ShiftError::NonFinite);
        }
        let sx = axis_index(rule, src.0);
        let sy = axis_index(rule, src.1);
        let rx = axis_index(rule, rec.0);
        let ry = axis_index(rule, rec.1);
        if sx != rx || sy != ry {
            cell_index_changed += 1;
        }
        if reconstructed_out_of_grid(rec.0, rec.1) {
            out_of_grid += 1;
        }
    }
    Ok(ShiftCount {
        origin,
        layout,
        rule,
        rows: exact.len(),
        cell_index_changed,
        out_of_grid,
    })
}

/// Parse an observe tape. SHA-256 must match [`OBSERVE_SHA256`].
pub fn parse_observe(bytes: &[u8]) -> Result<Vec<Rec>, ShiftError> {
    if bytes.len() != TAPE_RECORDS * RECORD_BYTES {
        return Err(ShiftError::TapeLength { bytes: bytes.len() });
    }
    let digest = sha256::hex32(&sha256::sha256(bytes));
    if digest != OBSERVE_SHA256 {
        return Err(ShiftError::TapeDigest { got: digest });
    }
    let mut out = Vec::with_capacity(TAPE_RECORDS);
    for i in 0..TAPE_RECORDS {
        let o = i * RECORD_BYTES;
        let mut f = [0f64; 4];
        for k in 0..4 {
            let b = o + 8 + k * 8;
            f[k] = f64::from_bits(u64::from_le_bytes(bytes[b..b + 8].try_into().unwrap()));
        }
        out.push(Rec {
            x: f[0],
            y: f[1],
            vx: f[2],
            vy: f[3],
        });
    }
    Ok(out)
}

/// Load an observe tape from a path.
pub fn load_observe(path: impl AsRef<Path>) -> Result<Vec<Rec>, ShiftError> {
    let path = path.as_ref();
    let bytes = fs::read(path).map_err(|_| ShiftError::TapeIo {
        path: path.display().to_string(),
    })?;
    parse_observe(&bytes)
}

/// Decode-plus-origin reconstruction of `x,y` for the named origin and layout.
///
/// Pack uses NVFP4 MidpointUp, global scale 1. Decode adds the named origin back.
pub fn decode_plus_origin(
    recs: &[Rec],
    origin: Origin,
    layout: Layout,
) -> Result<Vec<(f64, f64)>, ShiftError> {
    if recs.is_empty() {
        return Err(ShiftError::Empty);
    }
    let mut src = Vec::new();
    let mut origins = Vec::with_capacity(recs.len());
    match layout {
        Layout::Flat => {
            src.reserve(recs.len() * 2);
            for r in recs {
                let ox = origin.of(r.x);
                let oy = origin.of(r.y);
                origins.push((ox, oy));
                src.push((r.x - ox) as f32);
                src.push((r.y - oy) as f32);
            }
            let decoded = nvfp4::roundtrip(&src).map_err(ShiftError::Pack)?;
            Ok((0..recs.len())
                .map(|i| {
                    (
                        decoded[i * 2] as f64 + origins[i].0,
                        decoded[i * 2 + 1] as f64 + origins[i].1,
                    )
                })
                .collect())
        }
        Layout::Mixed => {
            src.reserve(recs.len() * 4);
            for r in recs {
                let ox = origin.of(r.x);
                let oy = origin.of(r.y);
                origins.push((ox, oy));
                src.push((r.x - ox) as f32);
                src.push((r.y - oy) as f32);
                src.push(r.vx as f32);
                src.push(r.vy as f32);
            }
            let decoded = nvfp4::roundtrip(&src).map_err(ShiftError::Pack)?;
            Ok((0..recs.len())
                .map(|i| {
                    (
                        decoded[i * 4] as f64 + origins[i].0,
                        decoded[i * 4 + 1] as f64 + origins[i].1,
                    )
                })
                .collect())
        }
    }
}

/// Measure one named pack on a tape.
pub fn measure(
    recs: &[Rec],
    origin: Origin,
    layout: Layout,
    rule: CellRule,
) -> Result<ShiftCount, ShiftError> {
    let exact: Vec<(f64, f64)> = recs.iter().map(|r| (r.x, r.y)).collect();
    let recon = decode_plus_origin(recs, origin, layout)?;
    count_shifts_named(&exact, &recon, origin, layout, rule)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn occupancy_rule_matches_named_formula() {
        assert_eq!(cell_index_occupancy(0.0), 0);
        assert_eq!(cell_index_occupancy(255.9), 0);
        assert_eq!(cell_index_occupancy(256.0), 1);
        let xf = (32768.0 * FIXED_SCALE).round() as i64;
        assert_eq!(cell_index_occupancy(32768.0), (xf >> 24).min(127));
    }

    #[test]
    fn unclamped_rule_does_not_clamp() {
        assert_eq!(cell_index_unclamped(-1.0), -1);
        let past = 128.0 * 256.0;
        assert!(cell_index_unclamped(past) >= 128);
        assert_eq!(cell_index_occupancy(past), 127);
    }

    #[test]
    fn identical_rows_count_zero_shifts() {
        let rows = [(10.0, 20.0), (300.0, 400.0)];
        let count = count_shifts(&rows, &rows, CellRule::Unclamped).unwrap();
        assert_eq!(count.cell_index_changed, 0);
        assert_eq!(count.out_of_grid, 0);
    }

    #[test]
    fn a_moved_cell_is_counted() {
        let exact = [(10.0, 10.0)];
        let recon = [(300.0, 10.0)];
        let count = count_shifts(&exact, &recon, CellRule::Unclamped).unwrap();
        assert_eq!(count.cell_index_changed, 1);
    }

    #[test]
    fn sha256_empty_known_answer() {
        assert_eq!(
            sha256::hex32(&sha256::sha256(b"")),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
    }
}
