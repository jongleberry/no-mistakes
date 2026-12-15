use super::RollbackableBlocks;

#[test]
fn disjoint_handlers_bound_probes_per_schema_creation() {
    for size in [64_usize, 1024] {
        let blocks = RollbackableBlocks::new(
            (0..size)
                .rev()
                .flat_map(|i| {
                    let start = 4 * i;
                    [(start, start + 3), (start + 1, start + 2)]
                })
                .collect(),
        );
        assert_eq!(blocks.0.len(), size);
        let mut probes = 0;
        for statement in 0..4 * size {
            assert_eq!(
                blocks.contains_counted(statement, || probes += 1),
                statement % 4 != 3
            );
        }
        assert!(probes <= 4 * size * (size.ilog2() as usize + 1));
    }
}
