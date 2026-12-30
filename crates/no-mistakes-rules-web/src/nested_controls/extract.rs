mod bindings;
mod content;
mod definition;
mod escapes;
mod facts;
mod lines;
mod loads;
mod module;
mod props;
mod uses;
mod visit;

use bindings::OwnChildren;
use oxc_ast::ast::{Expression, JSXAttribute, JSXAttributeValue, JSXChild, JSXExpression, Program};
use oxc_ast_visit::Visit;
use oxc_semantic::{Scoping, Semantic, SemanticBuilder};
use props::Ancestor;

use no_mistakes_core::fx::FxHashSet;

#[doc(hidden)]
pub use facts::FileControls;
pub(crate) use facts::{Component, DynamicLoad, Export, Item, Loaded, Target};
pub(crate) use props::{Kind, Location, UnanalyzableReason};

struct Owner<'p, 'a> {
    name: String,
    own: OwnChildren<'p, 'a>,
}

struct Collector<'s, 'p, 'a> {
    scoping: &'s Scoping,
    ancestor: Option<Ancestor>,
    matches: Vec<(u32, Kind)>,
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
    // Without JSX a file places no `children` and can only hand on what it
    // loads, so one that loads nothing needs no scope analysis or walk.
    if !program.source_type.is_jsx() && !source.contains("import") && !source.contains("require") {
        let mut facts = FileControls::default();
        let mut followed = FxHashSet::default();
        for statement in &program.body {
            module::read(statement, None, &mut facts, &mut followed);
        }
        return facts;
    }
    let built = semantic
        .is_none()
        .then(|| SemanticBuilder::new().build(program).semantic);
    let Some(semantic) = semantic.or(built.as_ref()) else {
        return FileControls::default();
    };
    let mut collector = Collector {
        scoping: semantic.scoping(),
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
        collector.owner = definition
            .filter(|found| {
                found.name == "default" || found.name.starts_with(|c: char| c.is_uppercase())
            })
            .map(|found| Owner {
                own: OwnChildren::of(found.params, found.body, collector.scoping),
                name: found.name,
            });
        collector.visit_statement(statement);
    }
    collector.finish(source)
}

impl<'a> Collector<'_, '_, 'a> {
    fn carries(&self, expression: &Expression<'_>) -> bool {
        self.owner
            .as_ref()
            .is_some_and(|owner| owner.own.carries_children(expression, self.scoping))
    }

    fn children_attribute(&mut self, attr: &JSXAttribute<'a>, ancestor: Option<Ancestor>) {
        match &attr.value {
            None | Some(JSXAttributeValue::StringLiteral(_)) => {}
            Some(JSXAttributeValue::Element(el)) => {
                self.ancestor = ancestor;
                self.visit_jsx_element(el);
            }
            Some(JSXAttributeValue::Fragment(frag)) => {
                self.ancestor = ancestor;
                self.visit_jsx_fragment(frag);
            }
            Some(JSXAttributeValue::ExpressionContainer(c)) => {
                self.child_expression(&c.expression, c.span.start, ancestor);
            }
        }
    }

    fn child_expression(
        &mut self,
        expression: &JSXExpression<'a>,
        span_start: u32,
        ancestor: Option<Ancestor>,
    ) {
        if let Some(expression) = expression.as_expression() {
            self.value(expression, span_start, ancestor);
        }
    }

    fn children(&mut self, children: &[JSXChild<'a>], ancestor: Option<Ancestor>) {
        for child in children {
            match child {
                JSXChild::Element(el) => {
                    self.ancestor = ancestor;
                    self.visit_jsx_element(el);
                }
                JSXChild::Fragment(frag) => {
                    self.ancestor = ancestor;
                    self.visit_jsx_fragment(frag);
                }
                JSXChild::Text(_) => {}
                JSXChild::ExpressionContainer(c) => {
                    self.child_expression(&c.expression, c.span.start, ancestor);
                }
                JSXChild::Spread(spread) => {
                    if let Some(outer) = ancestor {
                        let item = Item::Unanalyzable(UnanalyzableReason::ChildSpread);
                        self.record(spread.span.start, item, outer);
                    }
                    self.ancestor = None;
                    self.visit_jsx_spread_child(spread);
                }
            }
        }
    }

    fn check_nested(
        &mut self,
        span_start: u32,
        tag: Option<&str>,
        control: Option<Ancestor>,
        ancestor: Option<Ancestor>,
    ) -> bool {
        let Some(outer) = ancestor else {
            return false;
        };
        let item = match control {
            Some(Ancestor::Definite(inner)) => Item::Control(inner),
            Some(_) => Item::Unanalyzable(UnanalyzableReason::UncertainHref),
            None if !props::is_allowed_wrapper(tag) => {
                let reason = UnanalyzableReason::WrapperTag(tag.map(str::to_owned));
                Item::Unanalyzable(reason)
            }
            None => return false,
        };
        self.record(span_start, item, outer);
        true
    }
}
