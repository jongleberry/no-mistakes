use super::{CompiledOptions, RULE_ID};
use crate::codebase::ts_source::SourceStore;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::path::Path;

pub(super) fn check_file(
    root: &Path,
    path: &Path,
    opts: &CompiledOptions,
    sources: &SourceStore,
    defer_suppression: bool,
) -> Vec<RuleFinding> {
    super::super::scan_masked_file(
        super::super::MaskedFileContext::new(
            root,
            path,
            RULE_ID,
            &opts.allow,
            sources,
            defer_suppression,
        ),
        super::super::lexical_mask::swift_code_mask,
        |source, code, rel| {
            let calls = opts.print.find_iter(code).map(|mat| {
                let print_start = mat.start()
                    + mat
                        .as_str()
                        .find("print")
                        .expect("print regex match contains print");
                source[..print_start]
                    .bytes()
                    .filter(|&b| b == b'\n')
                    .count()
                    + 1
            });
            no_mistakes_rules_quality::swift_no_raw_print::evaluate(rel, calls, &opts.message)
        },
    )
}
