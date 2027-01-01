use super::{EmbeddedSqlOptions, FxHashSet, Program, Selection, Span};
use no_mistakes_core::codebase::ts_source::module_facts::TypeScriptModuleFacts;
use no_mistakes_core::config::v2::schema::EffectTargetConfig;
use no_mistakes_postgres_engine::executor_types::typed::{self, Inputs};

pub(super) fn collect(
    program: &Program<'_>,
    module: &TypeScriptModuleFacts,
    profile: &EmbeddedSqlOptions,
    selection: &Selection,
    declared_types: &[EffectTargetConfig],
) -> (
    FxHashSet<usize>,
    FxHashSet<usize>,
    FxHashSet<Span>,
    FxHashSet<Span>,
) {
    let declared = declared_types
        .iter()
        .map(|selector| (selector.module.as_str(), selector.export.as_str()))
        .collect::<FxHashSet<_>>();
    let declared = &declared;
    let types = module
        .imports
        .iter()
        .flat_map(|import| {
            import
                .bindings
                .iter()
                .filter(move |binding| {
                    profile.executor_type_names.contains(&binding.imported)
                        && (super::super::embedded::scoped_bindings::from_configured_module(
                            &import.specifier,
                            &profile.import_specifier,
                        ) || declared
                            .contains(&(import.specifier.as_str(), binding.imported.as_str())))
                })
                .map(|binding| binding.binding_id)
        })
        .collect::<FxHashSet<_>>();
    typed::collect(
        program,
        module,
        &types,
        Inputs {
            executor_names: &profile.executor_names,
            selected: &selection.selected,
            factories: &selection.factories,
            unsupported: &selection.unsupported,
            namespaces: &selection.namespaces,
            advisory_factory_defaults: &selection.advisory_factory_defaults,
            advisory_factory_members: &selection.advisory_factory_members,
        },
    )
}
