use crate::ast::with_program;
use crate::codebase::ts_source::SourceStore;
use anyhow::{anyhow, bail, Result};
use no_mistakes_postgres_rules::sql_statement_policy::{plan_evidence::ManifestExport, RULE_ID};
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{
    AssignmentTarget, BindingPattern, Declaration, Expression, Statement, VariableDeclaration,
    VariableDeclarationKind,
};
use std::collections::{BTreeSet, HashMap};
use std::path::Path;

pub(super) fn allowed_ids(
    root: &Path,
    sources: &SourceStore,
    manifests: &[ManifestExport],
) -> Result<BTreeSet<String>> {
    let option = format!("{RULE_ID} option planEvidence.scenarioManifests");
    let mut allowed = BTreeSet::new();
    for export in manifests {
        let path = no_mistakes_invocation::RepoPath::resolve_os_path(root, export.file());
        let file = export.file();
        let binding = export.binding();
        let source = sources
            .read_source_path(&path)
            .map_err(|_| anyhow!("{option}: cannot read {file}"))?;
        let ids = with_program(&path, source.as_ref(), |program, _| {
            binding_ids(program, binding)
        })
        .map_err(|_| anyhow!("{option}: failed to parse {file}"))?
        .ok_or_else(|| {
            anyhow!(
                "{option}: binding {binding} in {file} is not a static array of string literals"
            )
        })?;
        for id in ids {
            if !valid_scenario_id(&id) {
                bail!("{option}: invalid scenario id `{id}` in binding {binding} in {file}");
            }
            allowed.insert(id);
        }
    }
    Ok(allowed)
}

fn binding_ids(program: &oxc_ast::ast::Program<'_>, binding: &str) -> Option<Vec<String>> {
    let mut consts = HashMap::new();
    let mut alias = None;
    let mut reexport = false;
    for statement in &program.body {
        match statement {
            Statement::VariableDeclaration(decl) => note_consts(decl, &mut consts),
            Statement::ExportDeclaration(export) => {
                let Declaration::VariableDeclaration(decl) = &export.declaration else {
                    continue;
                };
                note_consts(decl, &mut consts);
                if decl.kind == VariableDeclarationKind::Const {
                    for declarator in &decl.declarations {
                        if const_name(&declarator.id) == Some(binding) {
                            alias = Some(binding.to_string());
                        }
                    }
                }
            }
            Statement::ExportNamedDeclaration(export) if !export.export_kind.is_type() => {
                for specifier in &export.specifiers {
                    if specifier.export_kind.is_type() {
                        continue;
                    }
                    if crate::ast::module_export_name(&specifier.exported) == binding {
                        alias = Some(crate::ast::module_export_name(&specifier.local).into_owned());
                    }
                }
            }
            Statement::ExportFromDeclaration(export) if !export.export_kind.is_type() => {
                for specifier in &export.specifiers {
                    if !specifier.export_kind.is_type()
                        && crate::ast::module_export_name(&specifier.exported) == binding
                    {
                        reexport = true;
                    }
                }
            }
            _ => {}
        }
    }
    if reexport {
        return None;
    }
    let local = alias?;
    if directly_mutates(program, &local) {
        return None;
    }
    string_array(consts.get(local.as_str())?)
}

fn directly_mutates(program: &oxc_ast::ast::Program<'_>, name: &str) -> bool {
    program.body.iter().any(|statement| {
        let Statement::ExpressionStatement(statement) = statement else {
            return false;
        };
        match &statement.expression {
            Expression::AssignmentExpression(assignment) => {
                assignment_names_binding(&assignment.left, name)
            }
            Expression::CallExpression(call) => call_mutates_binding(call, name),
            _ => false,
        }
    })
}

fn assignment_names_binding(target: &AssignmentTarget<'_>, name: &str) -> bool {
    match target {
        AssignmentTarget::AssignmentTargetIdentifier(identifier) => identifier.name == name,
        AssignmentTarget::ComputedMemberExpression(member) => {
            expression_is_binding(&member.object, name)
        }
        AssignmentTarget::StaticMemberExpression(member) => {
            expression_is_binding(&member.object, name)
        }
        _ => false,
    }
}

fn call_mutates_binding(call: &oxc_ast::ast::CallExpression<'_>, name: &str) -> bool {
    let Expression::StaticMemberExpression(member) = &call.callee else {
        return false;
    };
    expression_is_binding(&member.object, name)
        && matches!(
            member.property.name.as_str(),
            "copyWithin" | "fill" | "pop" | "push" | "reverse" | "shift" | "sort" | "splice"
                | "unshift"
        )
}

fn expression_is_binding(expr: &Expression<'_>, name: &str) -> bool {
    matches!(expr, Expression::Identifier(identifier) if identifier.name == name)
}

fn note_consts<'a>(
    decl: &'a VariableDeclaration<'a>,
    consts: &mut HashMap<&'a str, &'a Expression<'a>>,
) {
    if decl.kind != VariableDeclarationKind::Const {
        return;
    }
    for declarator in &decl.declarations {
        if let (Some(name), Some(init)) = (const_name(&declarator.id), declarator.init.as_ref()) {
            consts.insert(name, init);
        }
    }
}

fn const_name<'a>(pattern: &'a BindingPattern<'a>) -> Option<&'a str> {
    match pattern {
        BindingPattern::BindingIdentifier(id) => Some(id.name.as_str()),
        _ => None,
    }
}

fn string_array(expr: &Expression<'_>) -> Option<Vec<String>> {
    let Expression::ArrayExpression(array) = unwrap_ts_wrappers(expr) else {
        return None;
    };
    let mut ids = Vec::new();
    for element in &array.elements {
        let Some(Expression::StringLiteral(literal)) =
            element.as_expression().map(unwrap_ts_wrappers)
        else {
            return None;
        };
        ids.push(crate::ast::js_literal(literal).into_owned());
    }
    Some(ids)
}

fn valid_scenario_id(id: &str) -> bool {
    !id.is_empty()
        && id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
}
