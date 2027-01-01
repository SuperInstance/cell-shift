use cell_shift::{load_observe, measure, CellRule, Layout, Origin, OBSERVE_SHA256};
use std::path::PathBuf;

fn tape() -> Vec<cell_shift::Rec> {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/observe.bin");
    load_observe(&path).expect("observe tape")
}

/// First falsifier: rematch sitting counts. A crate that prints 0 shifts fails.
#[test]
fn corner_positions_alone_unclamped_rematch_1414() {
    let recs = tape();
    let count = measure(&recs, Origin::CellCorner, Layout::Flat, CellRule::Unclamped).unwrap();
    assert_eq!(count.origin, Origin::CellCorner);
    assert_eq!(count.layout, Layout::Flat);
    assert_eq!(count.rule, CellRule::Unclamped);
    assert_eq!(count.rows, 20736);
    assert_ne!(
        count.cell_index_changed, 0,
        "a pack that prints 0 shifts fails"
    );
    assert_eq!(count.cell_index_changed, 1414);
    assert_eq!(count.out_of_grid, 13);
}

#[test]
fn center_positions_alone_unclamped_rematch_1643() {
    let recs = tape();
    let count = measure(&recs, Origin::CellCenter, Layout::Flat, CellRule::Unclamped).unwrap();
    assert_eq!(count.origin.as_str(), "cell-center");
    assert_eq!(count.layout.as_str(), "Flat");
    assert_eq!(count.rule.as_str(), "unclamped");
    assert_ne!(count.cell_index_changed, 0);
    assert_eq!(count.cell_index_changed, 1643);
}

#[test]
fn mixed_pack_unclamped_rematch_3085() {
    let recs = tape();
    let count = measure(
        &recs,
        Origin::CellCorner,
        Layout::Mixed,
        CellRule::Unclamped,
    )
    .unwrap();
    assert_eq!(count.layout, Layout::Mixed);
    assert_ne!(count.cell_index_changed, 0);
    assert_eq!(count.cell_index_changed, 3085);
    assert_eq!(count.out_of_grid, 32);
}

#[test]
fn occupancy_tile_counts_are_named_beside_unclamped() {
    let recs = tape();
    let unclamped = measure(&recs, Origin::CellCorner, Layout::Flat, CellRule::Unclamped).unwrap();
    let occupancy = measure(
        &recs,
        Origin::CellCorner,
        Layout::Flat,
        CellRule::OccupancyTile,
    )
    .unwrap();
    assert_eq!(occupancy.rule, CellRule::OccupancyTile);
    assert_eq!(unclamped.cell_index_changed, 1414);
    assert_eq!(occupancy.cell_index_changed, 1403);
    assert_ne!(unclamped.cell_index_changed, occupancy.cell_index_changed);
}

#[test]
fn observe_sha_is_named() {
    assert_eq!(
        OBSERVE_SHA256,
        "02d13650a3bd5393a560970db3747b5033c93e7f68f4d7814ba8eae5650e4008"
    );
    let recs = tape();
    assert_eq!(recs.len(), 20736);
}

#[test]
fn zero_shift_on_the_sitting_pack_fails_the_falsifier() {
    let recs = tape();
    let count = measure(&recs, Origin::CellCorner, Layout::Flat, CellRule::Unclamped).unwrap();
    assert!(count.cell_index_changed > 0);
}
