use super::*;

struct CountedMode<'a, const MEMO: bool> {
    visits: &'a mut usize,
}

impl<const MEMO: bool> Mode for CountedMode<'_, MEMO> {
    const MEMO_ENABLED: bool = MEMO;

    fn on_visit(&mut self) {
        *self.visits += 1;
    }
}

pub(in super::super) fn analyze_counted<'f>(
    root: &NodeId,
    options: &Options,
    graph: &DepGraph,
    facts: &'f dyn TsFactLookup,
    site_inputs: (&FxHashMap<NodeId, Vec<&ResolvedCallSite>>, &builtins::CallIndex<'f>),
    contracts_and_paths: (&[ownership::Contract], &table_paths::TablePaths),
    (memo_enabled, visits): (bool, &mut usize),
) -> Outcome {
    if memo_enabled {
        let mut mode = CountedMode::<true> { visits };
        super::analyze_with_mode(root, options, graph, facts, site_inputs, contracts_and_paths, &mut mode)
    } else {
        let mut mode = CountedMode::<false> { visits };
        super::analyze_with_mode(root, options, graph, facts, site_inputs, contracts_and_paths, &mut mode)
    }
}
