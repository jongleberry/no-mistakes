use super::conditions::parse_condition;
use no_mistakes_core::codebase::swift::imports::{
    valid_swift_module_name, visit_swift_import_events, SwiftImportEvent,
};
pub(crate) use no_mistakes_rules_quality::swift_no_unguarded_darwin_import::Proof;

pub(super) fn valid_module_name(name: &str) -> bool {
    valid_swift_module_name(name)
}

pub(super) fn evaluate_imports<'a, T>(
    code: &'a str,
    mut evaluate: impl FnMut(usize, &'a str, &[Proof<'a>]) -> Option<T> + 'a,
) -> impl Iterator<Item = T> + 'a
where
    T: 'a,
{
    let mut guards = Vec::new();
    visit_swift_import_events(code).filter_map(move |event| match event {
        SwiftImportEvent::Directive {
            directive, tail, ..
        } => {
            update_guards(&mut guards, directive, tail);
            None
        }
        SwiftImportEvent::Import { module, line } => evaluate(line, module, &guards),
    })
}

fn update_guards<'a>(guards: &mut Vec<Proof<'a>>, directive: &str, tail: &'a str) {
    if directive != "#if" {
        guards.pop();
    }
    if directive != "#endif" {
        let proof = if directive == "#else" {
            Proof::None
        } else {
            parse_condition(tail)
        };
        guards.push(proof);
    }
}
