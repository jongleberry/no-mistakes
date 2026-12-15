use no_mistakes_ts_analysis::text::line_number;
use oxc_ast::ast::{
    BindingPattern, Declaration, Expression, ObjectPropertyKind, Program, Statement, StringLiteral,
    TSLiteral, TSType,
};
use oxc_span::GetSpan;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Default, Clone)]
pub(crate) struct LiteralSet {
    pub line: usize,
    pub values: BTreeSet<String>,
    pub unsupported: BTreeSet<usize>,
}

#[derive(Debug, Clone, Ord, PartialOrd, Eq, PartialEq)]
pub(crate) enum Target {
    Alias(String),
    Object(String),
}

pub(crate) type Targets = BTreeSet<Target>;
pub(crate) type Sets = BTreeMap<Target, LiteralSet>;

/// Only top-level declarations bind the configured module name. Export wrappers
/// do not change that scope.
fn collect(program: &Program<'_>, targets: &Targets) -> Sets {
    let mut sets = Sets::new();
    let source = program.source_text;
    for statement in &program.body {
        let declaration = match statement {
            Statement::ExportDeclaration(export) => Some(&export.declaration),
            other => other.as_declaration(),
        };
        match declaration {
            Some(Declaration::TSTypeAliasDeclaration(alias)) => {
                let key = Target::Alias(alias.id.name.to_string());
                if targets.contains(&key) {
                    let set = sets.entry(key).or_default();
                    set.line = line_number(source, alias.span.start);
                    collect_union(source, &alias.type_annotation, set);
                }
            }
            Some(Declaration::VariableDeclaration(vars)) if vars.kind.is_const() => {
                for var in &vars.declarations {
                    let BindingPattern::BindingIdentifier(id) = &var.id else {
                        continue;
                    };
                    let key = Target::Object(id.name.to_string());
                    if targets.contains(&key) {
                        let set = sets.entry(key).or_default();
                        set.line = line_number(source, id.span.start);
                        collect_object(source, var.init.as_ref(), set);
                    }
                }
            }
            _ => {}
        }
    }
    sets
}

fn collect_union(source: &str, ty: &TSType<'_>, set: &mut LiteralSet) {
    match ty {
        TSType::TSUnionType(union) => {
            for member in &union.types {
                collect_union(source, member, set);
            }
        }
        TSType::TSParenthesizedType(group) => collect_union(source, &group.type_annotation, set),
        TSType::TSLiteralType(lit) => {
            if let TSLiteral::StringLiteral(value) = &lit.literal {
                record(source, value, set);
            } else {
                set.unsupported.insert(line_number(source, lit.span.start));
            }
        }
        _ => {
            set.unsupported.insert(line_number(source, ty.span().start));
        }
    }
}

fn collect_object(source: &str, init: Option<&Expression<'_>>, set: &mut LiteralSet) {
    let Some(Expression::ObjectExpression(object)) = init.map(Expression::get_inner_expression)
    else {
        set.unsupported.insert(set.line);
        return;
    };
    for entry in &object.properties {
        let value = match entry {
            ObjectPropertyKind::ObjectProperty(prop) if !prop.key.is_computed() => {
                Some(prop.value.get_inner_expression())
            }
            _ => None,
        };
        if let Some(Expression::StringLiteral(value)) = value {
            record(source, value, set);
        } else {
            set.unsupported
                .insert(line_number(source, entry.span().start));
        }
    }
}

fn record(source: &str, value: &StringLiteral<'_>, set: &mut LiteralSet) {
    if let Some(text) = value.value.as_str() {
        set.values.insert(text.to_owned());
    } else {
        set.unsupported
            .insert(line_number(source, value.span.start));
    }
}

pub(super) fn for_file(
    context: &super::TsFactContext,
    path: &std::path::Path,
    program: &Program<'_>,
) -> Option<std::sync::Arc<Sets>> {
    let targets = context.literal_targets.get(path)?;
    Some(std::sync::Arc::new(collect(program, targets)))
}
