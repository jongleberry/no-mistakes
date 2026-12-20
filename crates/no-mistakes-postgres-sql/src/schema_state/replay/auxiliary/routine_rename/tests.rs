use super::{inherit_inventory_gaps, SchemaState};
use std::cell::Cell;
use std::collections::BTreeSet;

#[test]
fn qualified_moves_skip_old_global_and_local_gaps_but_keep_imports() {
    for size in [64_usize, 1024] {
        let mut state = SchemaState::default();
        let source = String::from("fresh");
        let local = BTreeSet::from([source.clone()]);
        for order in 1..=size + 1 {
            state.routine_gap_index.insert(order, order * 2, None);
            state
                .routine_gap_index
                .insert(order, order * 2 + 1, Some(&local));
        }
        state.last_routine_inventory_drop = Some(size + 1);
        state.routine_schema_start.insert(source.clone(), size);
        state
            .routine_inventory_imports
            .insert(source.clone(), BTreeSet::from([2]));
        let visits = Cell::new(0_usize);
        for _ in 0..size {
            inherit_inventory_gaps(&mut state, Some(&source), None, true, "dest", || {
                visits.set(visits.get() + 1);
            });
        }
        assert_eq!(
            state.routine_inventory_imports["dest"],
            BTreeSet::from([2, size * 2 + 2, size * 2 + 3])
        );
        let visits = visits.get();
        assert!(
            visits > 0 && visits <= 2 * size * (size.ilog2() as usize + 3),
            "{visits} probes for {size} moves"
        );
    }
}

#[test]
fn unknown_source_indexes_imported_gaps_once() {
    for size in [64, 1024] {
        let mut state = SchemaState {
            last_routine_inventory_drop: Some(size),
            ..SchemaState::default()
        };
        state.routine_schema_start.insert("fresh".into(), size);
        for index in 0..size {
            state.opaque_routine_statements.insert(
                index,
                super::OpaqueRoutineScope::InventoryDrop {
                    order: index + 1,
                    database: None,
                    schemas: Some(BTreeSet::from(["fresh".into()])),
                },
            );
            state
                .routine_inventory_imports
                .insert(format!("schema_{index}"), BTreeSet::from([index / 2]));
        }
        let visits = Cell::new(0);
        inherit_inventory_gaps(&mut state, None, None, false, "dest", || {
            visits.set(visits.get() + 1);
        });
        assert_eq!(
            state.routine_inventory_imports["dest"],
            (0..size / 2).collect()
        );
        assert_eq!(visits.get(), size * 2);
    }
}
