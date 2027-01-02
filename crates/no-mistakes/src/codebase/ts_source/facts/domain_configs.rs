use oxc_ast::ast::Program;
use std::path::Path;

pub(crate) fn apply_config_facts(
    facts: &mut super::super::TsFileFacts,
    (path, program, source): (&Path, &Program<'_>, &str),
    requested: bool,
    parsed: bool,
) {
    facts.next_mappings = next_mappings(path, program, requested, !parsed);
    facts.sveltekit_config = sveltekit_config(path, program, source, requested, !parsed);
    facts.next_mount =
        crate::playwright::analysis::mount::prepared(path, requested && parsed, program, source);
    if requested && parsed {
        facts.next_metadata_exports =
            no_mistakes_playwright::next_metadata_exports::generated_exports(
                program,
                source,
                facts.symbols.as_deref(),
            );
    }
}

pub(crate) fn next_mappings(
    path: &Path,
    program: &Program<'_>,
    requested: bool,
    failed: bool,
) -> Option<Box<no_mistakes_playwright::nextjs_redirect_destinations::mappings::Mappings>> {
    use no_mistakes_playwright::nextjs_redirect_destinations::mappings;
    let name = path.file_name()?.to_str()?;
    (requested && crate::codebase::config::NEXT_CONFIG_NAMES.contains(&name))
        .then(|| Box::new(mappings::collect(path, (!failed).then_some(program))))
}

pub(crate) fn sveltekit_config(
    path: &Path,
    program: &Program<'_>,
    source: &str,
    requested: bool,
    failed: bool,
) -> Option<Box<no_mistakes_playwright::sveltekit::SvelteKitConfig>> {
    use no_mistakes_playwright::sveltekit;
    if !requested || !sveltekit::is_config_file(path) {
        return None;
    }
    let cfg = if failed {
        sveltekit::SvelteKitConfig::unreadable_parse(1)
    } else {
        sveltekit::config::parse_config_from_program(program, source)
    };
    Some(Box::new(cfg))
}
