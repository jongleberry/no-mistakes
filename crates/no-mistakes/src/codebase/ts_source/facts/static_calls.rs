//! Every call and `new` of one program, for the `staticCallProperties` query:
//! what the callee can be, and what each argument holds at run time as far as
//! one file proves it.

use oxc_ast::ast::{Argument, Expression, Program};
use oxc_ast::AstKind;
use oxc_span::GetSpan;

mod bindings;
mod callee;
mod object;
mod origin;
mod require;
mod values;
mod variable;

/// One call or `new` expression.
#[derive(Debug, Clone)]
pub struct StaticCallFact {
    pub line: u32,
    pub candidates: Vec<CalleeCandidate>,
    /// Called through `.call`, `.apply` or `.bind`, which moves the arguments.
    pub indirect: bool,
    pub arguments: Vec<CallArgument>,
}

/// Something the callee can be.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CalleeCandidate {
    pub callee: Callee,
    /// False when it is only one of the things the callee may be.
    pub certain: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Callee {
    /// The identifier written as the callee.
    Written(String),
    /// An export of a module; `name` is `None` when the export is not known.
    Imported {
        module: String,
        name: Option<String>,
    },
}

#[derive(Debug, Clone)]
pub enum CallArgument {
    Spread,
    Imported,
    Other,
    Object(Vec<ObjectEntry>),
}

#[derive(Debug, Clone)]
pub enum ObjectEntry {
    Spread,
    /// `__proto__: value`, which can supply an inherited property.
    Prototype,
    /// `key` is `None` for a computed key that is not static.
    Property {
        key: Option<String>,
        value: PropertyValue,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PropertyValue {
    Static(String),
    Imported,
    NotStatic,
    Method,
    Getter,
    Setter,
}

/// The facts of one file, when its `staticCallProperties` query asks for them.
pub(crate) fn for_plan(
    plan: super::TsFactPlan,
    context: &super::TsFactContext,
    path: &std::path::Path,
    program: &Program<'_>,
) -> Option<std::sync::Arc<Vec<StaticCallFact>>> {
    (plan.static_calls && context.static_call_files.contains(path))
        .then(|| std::sync::Arc::new(collect(program)))
}

fn collect(program: &Program<'_>) -> Vec<StaticCallFact> {
    // A declaration file has no runtime calls.
    if program.source_type.is_typescript_definition() {
        return Vec::new();
    }
    // The walk and the binding lookups both need the node table.
    let built = oxc_semantic::SemanticBuilder::new()
        .with_build_nodes(true)
        .build(program);
    let semantic = &built.semantic;
    let source = program.source_text;
    let mut collector = Collector {
        bindings: bindings::Bindings::new(semantic),
        found: Vec::new(),
    };
    for node in semantic.nodes().iter() {
        match node.kind() {
            AstKind::CallExpression(call) => {
                collector.record(call.span().start, &call.callee, &call.arguments);
            }
            AstKind::NewExpression(new) => {
                collector.record(new.span().start, &new.callee, &new.arguments);
            }
            _ => {}
        }
    }
    let mut found = collector.found;
    found.sort_by_key(|(offset, _)| *offset);
    let mut line = 1;
    let mut counted = 0;
    found
        .into_iter()
        .map(|(offset, mut call)| {
            let offset = offset as usize;
            line += source[counted..offset]
                .bytes()
                .filter(|byte| *byte == b'\n')
                .count() as u32;
            counted = offset;
            call.line = line;
            call
        })
        .collect()
}

struct Collector<'s, 'a> {
    bindings: bindings::Bindings<'s, 'a>,
    found: Vec<(u32, StaticCallFact)>,
}

impl<'a> Collector<'_, 'a> {
    fn record(&mut self, offset: u32, callee: &'a Expression<'a>, arguments: &'a [Argument<'a>]) {
        let (candidates, indirect) = callee::candidates(&mut self.bindings, callee);
        if candidates.is_empty() {
            return;
        }
        let arguments = arguments
            .iter()
            .map(|argument| match argument.as_expression() {
                Some(expression) => object::argument(&mut self.bindings, expression),
                None => CallArgument::Spread,
            })
            .collect();
        self.found.push((
            offset,
            StaticCallFact {
                line: 0,
                candidates,
                indirect,
                arguments,
            },
        ));
    }
}
