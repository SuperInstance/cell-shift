# cell-shift guide

## Why a shift count exists

NVFP4 decode-plus-origin can move a reconstructed coordinate into another spasim cell. Max error can stay named while occupancy still changes. `occupancy-tile` reads exact positions. This crate counts the change.

## Named rules

| Name | Rule |
|---|---|
| cell-corner origin | `floor(coord/256)*256` |
| cell-center origin | `floor(coord/256)*256 + 128` |
| Flat layout | `x` then `y` as f32 of `(coord - origin)`, pad to a multiple of 16 |
| Mixed layout | per record: origin-relative `x`, `y`, then raw `vx`, `vy` |
| unclamped cell | `xf = round(coord * 65536) as i64`; `cx = xf >> 24` |
| occupancy-tile cell | `xf = round(x * 65536)`; if `xf < 0` then 0; else `cx = min(xf >> 24, 127)` |
| out-of-grid | reconstructed unclamped index outside `0..127` |

Decode adds the named origin back. Pack uses MidpointUp and global scale 1.

## Sitting rematch

Observe tape SHA-256 `02d13650a3bd5393a560970db3747b5033c93e7f68f4d7814ba8eae5650e4008`. 20736 records.

| Origin | Layout | Rule | cell-index changes | out-of-grid |
|---|---|---|---:|---:|
| cell-corner | Flat | unclamped | 1414 | 13 |
| cell-center | Flat | unclamped | 1643 | rematch |
| cell-corner | Mixed | unclamped | 3085 | 32 |
| cell-corner | Flat | occupancy-tile | 1403 | unclamped out-of-grid stays 13 |

A crate that prints 0 shifts on the corner Flat pack fails.

## Caller job

1. Load the observe tape and check the SHA-256.
2. Name origin and layout.
3. Call `decode_plus_origin`.
4. Call `measure` or `count_shifts_named` with the named cell rule.
5. Keep unclamped and occupancy-tile counts on separate records.
