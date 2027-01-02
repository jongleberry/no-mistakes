mod bindings;
mod children;
mod content;
mod definition;
mod escapes;
mod facts;
mod formatters;
mod interactive;
mod labels;
mod lines;
mod loads;
mod messages;
mod mocks;
mod module;
mod native;
mod parameters;
mod props;
mod render;
mod uses;
mod values;
mod visit;

use bindings::OwnChildren;
use oxc_ast::ast::{Expression, Program};
use oxc_ast_visit::Visit;
use oxc_semantic::{Scoping, Semantic, SemanticBuilder};

use no_mistakes_core::fx::{FxHashMap, FxHashSet};

pub(crate) use facts::{Component, DynamicLoad, Export, FileControls, Item, Loaded, Target};
pub(crate) use interactive::{Interactive, UncertainInteractive};
pub(crate) use props::{Ancestor, Kind, Location, ReportMode, UnanalyzableReason};
pub(crate) use render::{Render, Supply};

struct Owner<'p, 'a> {
    name: String,
    own: OwnChildren<'p, 'a>,
}

struct Collector<'s, 'p, 'a> {
    labels: labels::Labels,
    source: &'s str,
    scoping: &'s Scoping,
    nodes: &'s oxc_semantic::AstNodes<'a>,
    child_inputs: FxHashSet<oxc_semantic::SymbolId>,
    primitives: FxHashSet<oxc_semantic::SymbolId>,
    arrays: FxHashSet<oxc_semantic::SymbolId>,
    fields: FxHashMap<oxc_semantic::SymbolId, FxHashSet<String>>,
    mocks: FxHashMap<oxc_semantic::SymbolId, (String, String)>,
    held: FxHashMap<oxc_semantic::SymbolId, Render>,
    ancestor: Option<Ancestor>,
    matches: Vec<(u32, Kind, ReportMode)>,
    facts: FileControls,
    owner: Option<Owner<'p, 'a>>,
    /// Where a reference is part of a form that is followed.
    followed: FxHashSet<u32>,
    /// `import()` / `require()` spans already recorded, with or without picked names.
    loaded_spans: FxHashSet<u32>,
    /// Inside an unsupported wrapper that itself sits inside a button or link.
    wrapped_in_control: bool,
    /// Guard against re-entering default `children` evaluation.
    checking_default: bool,
}

/// `semantic` is the shared pass's scope analysis, when it built one.
pub(super) fn collect(
    source: &str,
    program: &Program<'_>,
    semantic: Option<&Semantic<'_>>,
) -> FileControls {
    // A plain script can still export a formatter or hand on a load.
    if !program.source_type.is_jsx()
        && !source.contains("import")
        && !source.contains("require")
        && !source.contains("function")
    {
        let mut facts = FileControls::default();
        let mut followed = FxHashSet::default();
        for statement in &program.body {
            module::read(statement, None, &mut facts, &mut followed);
        }
        return facts;
    }
    let built = semantic.is_none().then(|| {
        SemanticBuilder::new()
            .with_build_nodes(true)
            .build(program)
            .semantic
    });
    let Some(semantic) = semantic.or(built.as_ref()) else {
        return FileControls::default();
    };
    let mut collector = Collector {
        source,
        labels: labels::Labels::default(),
        scoping: semantic.scoping(),
        nodes: semantic.nodes(),
        child_inputs: FxHashSet::default(),
        primitives: FxHashSet::default(),
        arrays: FxHashSet::default(),
        fields: FxHashMap::default(),
        mocks: FxHashMap::default(),
        held: FxHashMap::default(),
        ancestor: None,
        matches: Vec::new(),
        facts: FileControls::default(),
        owner: None,
        followed: FxHashSet::default(),
        loaded_spans: FxHashSet::default(),
        wrapped_in_control: false,
        checking_default: false,
    };
    for statement in &program.body {
        let definition = module::read(
            statement,
            Some(collector.scoping),
            &mut collector.facts,
            &mut collector.followed,
        );
        let body = definition.as_ref().map(|d| d.body);
        collector.owner = definition
            .filter(|found| {
                found.name == "default" || found.name.starts_with(|c: char| c.is_uppercase())
            })
            .map(|found| Owner {
                own: OwnChildren::of(found.params, found.body, collector.scoping),
                name: found.name,
            });
        collector.mock_factory(statement);
        collector.visit_statement(statement);
        collector.record_formatter(statement);
        if let (Some(owner), Some(body)) = (&collector.owner, body) {
            if collector
                .scoping
                .get_root_binding(owner.name.as_str().into())
                .is_some_and(|id| {
                    collector.scoping.symbol_is_mutated(id)
                        || !collector.scoping.symbol_redeclarations(id).is_empty()
                })
            {
                continue;
            }
            let output = collector.output(body);
            let default = owner
                .own
                .default_children
                .map(|(expr, _)| collector.render(expr, None));
            let component = collector
                .facts
                .components
                .entry(owner.name.clone())
                .or_default();
            component.output = Some(output);
            component.default = default;
        }
    }
    collector.import_reads(program);
    collector.finish(source)
}

impl Collector<'_, '_, '_> {
    fn carries(&self, expression: &Expression<'_>) -> bool {
        self.owner
            .as_ref()
            .is_some_and(|owner| owner.own.carries_children(expression, self.scoping))
    }
}
