# cell-shift agent contract

## Call

- `load_observe(path) -> Result<Vec<Rec>, ShiftError>`
- `parse_observe(bytes) -> Result<Vec<Rec>, ShiftError>`
- `decode_plus_origin(recs, origin, layout) -> Result<Vec<(f64, f64)>, ShiftError>`
- `count_shifts(exact, reconstructed, rule) -> Result<ShiftCount, ShiftError>`
- `count_shifts_named(exact, reconstructed, origin, layout, rule) -> Result<ShiftCount, ShiftError>`
- `measure(recs, origin, layout, rule) -> Result<ShiftCount, ShiftError>`
- `cell_index_unclamped(v) -> i64`
- `cell_index_occupancy(v) -> i64`

Name origin, layout, and cell rule on every count.

## Success

`Ok(ShiftCount)` names origin, layout, rule, row count, cell-index changes, and out-of-grid rows.

On the sitting tape, cell-corner Flat unclamped rematches 1414 changes and 13 out-of-grid rows. Mixed unclamped rematches 3085 changes and 32 out-of-grid rows. Cell-center Flat unclamped rematches 1643 changes.

## Failure

| Error | Meaning |
|---|---|
| `ShiftError::TapeIo` | the observe path could not be read |
| `ShiftError::TapeLength` | the tape length was not 20736 records of 40 bytes |
| `ShiftError::TapeDigest` | the SHA-256 did not match the named observe digest |
| `ShiftError::LengthMismatch` | exact rows and reconstructed rows differed |
| `ShiftError::Empty` | no rows were present |
| `ShiftError::NonFinite` | a coordinate was NaN or infinite |
| `ShiftError::Pack` | the NVFP4 pack refused |

On any error, emit no count.

## Invariants

- Origin, layout, and cell rule stay named on every count.
- Unclamped counts stay distinct from occupancy-tile counts.
- Out-of-grid uses the unclamped reconstructed index outside `0..127`.
- A sitting pack that prints 0 shifts fails.
- This crate does not claim dyadic recovery.

## Out of scope

GPU kernels, NVFP4 GEMM, rate claims, occupancy-grid construction, origin receipts, and wall-clock timing.

## Does not prove

A matching shift count does not prove dyadic recovery.

An occupancy-tile count does not prove the unclamped sitting count.

A reconstructed row inside the grid does not prove the cell index stayed put.

A rematched count does not prove an exclusive NVFP4 rate.
