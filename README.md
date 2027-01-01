# cell-shift

`cell-shift` counts rows whose occupancy cell index differs after NVFP4 decode-plus-origin, and counts reconstructed rows outside the named grid.

`occupancy-tile` reads exact positions. `origin-tile` reports max error and dyadic miss. This crate names the cell-index change.

Every count names origin, layout, and whether the cell rule is unclamped or occupancy-tile.

This is an independent crate. The library has no dependencies. The NVFP4 pack rule is copied into the crate.

## Install

The library name is `cell_shift`.

```rust
use cell_shift::{count_shifts, CellRule};

let exact = [(10.0, 10.0)];
let recon = [(10.0, 10.0)];
let count = count_shifts(&exact, &recon, CellRule::Unclamped).unwrap();
assert_eq!(count.cell_index_changed, 0);
```

## Level 1 — exact positions are not a decoded pack

An unchanged source row is not a decode-plus-origin row.

## Level 2 — name origin, layout, and cell rule

Cell-corner origin is `floor(coord/256)*256`. Cell-center origin is that corner plus 128. Layout `Flat` packs `x` then `y`. Layout `Mixed` packs `x`, `y`, `vx`, `vy`.

Unclamped rule: `xf = round(coord * 65536) as i64`; `cx = xf >> 24`. Occupancy-tile rule: `xf = round(x * 65536)`; `cx = min(xf >> 24, 127)`, with negative `xf` clamped to cell 0.

## Level 3 — rematch sitting counts

On the sitting observe tape, cell-corner Flat positions packed alone rematch unclamped cell-index changes 1414 and unclamped out-of-grid rows 13. Cell-center Flat rematches unclamped cell-index changes 1643. The mixed pack rematches unclamped cell-index changes 3085 and out-of-grid rows 32. A count of 0 shifts on that pack fails.

## Level 4 — what a matching count does not prove

A matching count is a remeasure. It is not dyadic recovery. Occupancy-tile counts are a different index from the unclamped sitting counts.

## For agents

1. Name origin, layout, and cell rule before counting.
2. Decode-plus-origin first. Then count.
3. Keep unclamped counts distinct from occupancy-tile counts.
4. Out-of-grid uses the unclamped reconstructed index outside `0..127`.
5. Read [docs/guide.md](docs/guide.md) and [docs/agents.md](docs/agents.md).

## License

MIT OR Apache-2.0.
