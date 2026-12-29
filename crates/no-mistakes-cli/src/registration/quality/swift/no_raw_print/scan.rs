use super::CompiledOptions;
use no_mistakes_rule_kernel::finding::RuleFinding;

pub(super) fn detect(
    opts: &CompiledOptions,
    source: &str,
    code: &str,
    rel: &str,
) -> Vec<RuleFinding> {
    let calls = opts.print.find_iter(code).filter_map(|mat| {
        let print_start = mat.start()
            + mat
                .as_str()
                .find("print")
                .expect("print regex match contains print");
        if is_declared_name(&code[..print_start]) {
            return None;
        }
        let newlines = source[..print_start].bytes().filter(|&b| b == b'\n');
        Some(newlines.count() + 1)
    });
    no_mistakes_rules_quality::swift_no_raw_print::evaluate(rel, calls, &opts.message)
}

fn is_declared_name(before: &str) -> bool {
    before.trim_end().strip_suffix("func").is_some_and(|rest| {
        !rest.ends_with(|c: char| c.is_alphanumeric() || matches!(c, '_' | '.'))
    })
}
