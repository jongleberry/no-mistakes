use super::bindings::Bindings;
use crate::codebase::ts_resolver::normalize_path;
use crate::config::v2::schema::TestPlanJsonAsset;
use oxc_ast::ast::{Argument, BindingPattern, CallExpression, Expression, IdentifierReference};
use oxc_syntax::{operator::BinaryOperator, symbol::SymbolId};
use std::path::{Path, PathBuf};

#[derive(Debug, PartialEq)]
pub struct RecordLookup {
    pub wrapper: String,
    pub field: String,
    pub steps: Vec<(PathBuf, String, String)>,
}

impl RecordLookup {
    pub fn matches(&self, root: &Path, policy: &TestPlanJsonAsset) -> bool {
        let steps = &policy.key_join;
        self.field == policy.record_key.as_deref().unwrap_or("id")
            && self.steps.len() == steps.len()
            && self
                .steps
                .iter()
                .zip(steps)
                .all(|((path, key, select), step)| {
                    path.strip_prefix(root).ok() == Some(Path::new(&step.file))
                        && *key == step.record_key
                        && *select == step.select
                })
    }
}

impl<'a> Bindings<'a, '_> {
    // Prove a chain of strict find calls back to the accessor argument.
    // Any other read could depend on the enclosing array as a whole.
    pub(super) fn record_lookup(
        &self,
        importer: &Path,
        id: &IdentifierReference<'a>,
        accessor: SymbolId,
    ) -> Option<RecordLookup> {
        let nodes = self.semantic.nodes();
        let function = self.declaration(accessor).as_function()?;
        let param = function
            .params
            .items
            .first()?
            .pattern
            .get_binding_identifier()?
            .symbol_id();
        let scope = self.semantic.scoping();
        let symbol = self.symbol(id)?;
        self.declaration(symbol).as_import_default_specifier()?;
        if scope.symbol_is_mutated(param) {
            return None;
        }
        let wrapper = nodes
            .parent_kind(id.node_id())
            .as_static_member_expression()?;
        let call = nodes
            .parent_kind(nodes.parent_id(wrapper.node_id()))
            .as_call_expression()?;
        let (array, field, mut rhs) = self.find_lookup(call)?;
        if array.node_id() != wrapper.node_id() {
            return None;
        }
        let mut steps = Vec::new();
        while let Some(member) = rhs.get_member_expr() {
            let (path, select, next) = self.join_table(importer, member.object())?;
            steps.push((
                path,
                member.static_property_name()?.as_str()?.to_owned(),
                select.to_owned(),
            ));
            rhs = next;
        }
        let key = rhs.get_identifier_reference()?;
        (self.symbol(key)? == param).then(|| RecordLookup {
            wrapper: wrapper.property.name.to_string(),
            field: field.to_owned(),
            steps,
        })
    }

    fn join_table(
        &self,
        importer: &Path,
        object: &'a Expression<'a>,
    ) -> Option<(PathBuf, &'a str, &'a Expression<'a>)> {
        let scope = self.semantic.scoping();
        let nodes = self.semantic.nodes();
        let binding = self.symbol(object.get_identifier_reference()?)?;
        // Single-use intermediates cannot escape, be mutated or form a cycle.
        let decl = self.declaration(binding).as_variable_declarator()?;
        if scope.get_resolved_reference_ids(binding).len() != 1
            || !matches!(decl.id, BindingPattern::BindingIdentifier(_))
        {
            return None;
        }
        let Expression::CallExpression(find) = decl.init.as_ref()? else {
            return None;
        };
        let (Expression::Identifier(table), select, next) = self.find_lookup(find)? else {
            return None;
        };
        let table = self.symbol(table)?;
        let spec = self.declaration(table).as_import_default_specifier()?;
        let import = nodes.parent_kind(spec.node_id()).as_import_declaration()?;
        if scope.get_resolved_reference_ids(table).len() != 1
            || !import.source.value.as_str()?.starts_with('.')
        {
            return None;
        }
        let path = normalize_path(&importer.parent()?.join(import.source.value.as_str()?));
        Some((path, select, next))
    }

    fn find_lookup(
        &self,
        call: &'a CallExpression<'a>,
    ) -> Option<(&'a Expression<'a>, &'a str, &'a Expression<'a>)> {
        let Expression::StaticMemberExpression(method) = &call.callee else {
            return None;
        };
        let [Argument::ArrowFunctionExpression(predicate)] = call.arguments.as_slice() else {
            return None;
        };
        if method.property.name != "find" || predicate.r#async {
            return None;
        }
        let row = predicate
            .params
            .items
            .first()?
            .pattern
            .get_binding_identifier()?;
        let Expression::BinaryExpression(eq) = predicate.get_expression()? else {
            return None;
        };
        let Expression::StaticMemberExpression(field) = &eq.left else {
            return None;
        };
        let base = field.object.get_identifier_reference()?;
        (eq.operator == BinaryOperator::StrictEquality && self.symbol(base)? == row.symbol_id())
            .then_some((&method.object, field.property.name.as_str(), &eq.right))
    }
}
