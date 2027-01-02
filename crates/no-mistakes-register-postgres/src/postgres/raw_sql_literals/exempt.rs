use no_mistakes_core::fx::FxHashMap;
use no_mistakes_postgres_engine::embedded::scoped_bindings::from_configured_module;
use no_mistakes_postgres_engine::sql_statement_policy::RawSqlExemptCall;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{ChainElement, Expression, Program};
use oxc_semantic::{Scoping, SymbolFlags, SymbolId};

mod imports;
use imports::{collect_imported_bindings, ImportedBinding};

pub(super) struct ExemptMatcher<'a> {
    scoping: &'a Scoping,
    imported: FxHashMap<SymbolId, ImportedBinding>,
    global_paths: Vec<Vec<&'a str>>,
    imported_rules: Vec<(&'a str, Vec<&'a str>)>,
}

impl<'a> ExemptMatcher<'a> {
    pub(super) fn new(
        program: &Program<'_>,
        scoping: &'a Scoping,
        configured: &'a [RawSqlExemptCall],
    ) -> Self {
        let mut global_paths = Vec::new();
        let mut imported_rules = Vec::new();
        for entry in configured {
            let segments: Vec<&str> = entry.name.split('.').collect();
            match &entry.module {
                Some(module) => imported_rules.push((module.as_str(), segments)),
                None => global_paths.push(segments),
            }
        }
        let imported = if imported_rules.is_empty() {
            FxHashMap::default()
        } else {
            collect_imported_bindings(program, scoping)
        };
        Self {
            scoping,
            imported,
            global_paths,
            imported_rules,
        }
    }

    pub(super) fn is_exempt_callee(&self, expr: &Expression<'_>) -> bool {
        if self.global_paths.is_empty() && self.imported_rules.is_empty() {
            return false;
        }
        let mut segments = Vec::new();
        let mut current = unwrap_ts_wrappers(expr);
        while let Some((segment, object)) = peel_member(current) {
            segments.push(segment);
            current = unwrap_ts_wrappers(object);
        }
        segments.reverse();
        match current {
            Expression::CallExpression(call) => {
                !segments.is_empty() && self.is_exempt_callee(&call.callee)
            }
            Expression::ChainExpression(chain) => match &chain.expression {
                ChainElement::CallExpression(call) => {
                    !segments.is_empty() && self.is_exempt_callee(&call.callee)
                }
                _ => false,
            },
            Expression::Identifier(ident) => self.matches_identifier(ident, &segments),
            _ => false,
        }
    }

    fn matches_identifier(
        &self,
        ident: &oxc_ast::ast::IdentifierReference<'_>,
        segments: &[&str],
    ) -> bool {
        match self.scoping.get_reference(ident.reference_id()).symbol_id() {
            None => self.matches_unshadowed_global(ident.name.as_str(), segments),
            Some(symbol_id) if is_ambient_global(self.scoping, symbol_id) => {
                self.matches_unshadowed_global(ident.name.as_str(), segments)
            }
            Some(symbol_id) => match self.imported.get(&symbol_id) {
                Some(ImportedBinding::Direct { module, export }) => {
                    self.matches_imported(module, Some(export.as_str()), segments)
                }
                Some(ImportedBinding::Namespace { module }) => {
                    !segments.is_empty() && self.matches_imported(module, None, segments)
                }
                Some(ImportedBinding::CjsModule { module }) => {
                    self.matches_imported(module, Some("default"), segments)
                        || (!segments.is_empty() && self.matches_imported(module, None, segments))
                }
                None => false,
            },
        }
    }

    fn matches_unshadowed_global(&self, root: &str, segments: &[&str]) -> bool {
        self.matches_global(root, segments)
            || (root == "globalThis"
                && !segments.is_empty()
                && self.matches_global(segments[0], &segments[1..]))
    }

    fn matches_global(&self, root: &str, rest: &[&str]) -> bool {
        self.global_paths
            .iter()
            .any(|path| path.len() == rest.len() + 1 && path[0] == root && path[1..] == *rest)
    }

    fn matches_imported(&self, module: &str, head: Option<&str>, rest: &[&str]) -> bool {
        self.imported_rules.iter().any(|(cfg_module, cfg_path)| {
            if !from_configured_module(module, cfg_module) {
                return false;
            }
            match head {
                Some(head) => {
                    cfg_path.len() == rest.len() + 1
                        && cfg_path[0] == head
                        && cfg_path[1..] == *rest
                }
                None => cfg_path.as_slice() == rest,
            }
        })
    }
}

pub(super) fn is_unshadowed_string_raw(tag: &Expression<'_>, scoping: &Scoping) -> bool {
    let Expression::StaticMemberExpression(member) = unwrap_ts_wrappers(tag) else {
        return false;
    };
    member.property.name == "raw"
        && matches!(
            unwrap_ts_wrappers(&member.object),
            Expression::Identifier(ident)
                if ident.name == "String"
                    && scoping
                        .get_reference(ident.reference_id())
                        .symbol_id()
                        .is_none_or(|id| is_ambient_global(scoping, id))
        )
}

fn peel_member<'a>(expr: &'a Expression<'a>) -> Option<(&'a str, &'a Expression<'a>)> {
    match expr {
        Expression::StaticMemberExpression(member) => {
            Some((member.property.name.as_str(), &member.object))
        }
        Expression::ComputedMemberExpression(member) => {
            Some((static_string_key(&member.expression)?, &member.object))
        }
        Expression::ChainExpression(chain) => match &chain.expression {
            ChainElement::StaticMemberExpression(member) => {
                Some((member.property.name.as_str(), &member.object))
            }
            ChainElement::ComputedMemberExpression(member) => {
                Some((static_string_key(&member.expression)?, &member.object))
            }
            _ => None,
        },
        _ => None,
    }
}

fn is_ambient_global(scoping: &Scoping, symbol_id: SymbolId) -> bool {
    scoping
        .symbol_flags(symbol_id)
        .contains(SymbolFlags::Ambient)
        && scoping.symbol_scope_id(symbol_id) == scoping.root_scope_id()
}

fn static_string_key<'a>(expr: &'a Expression<'a>) -> Option<&'a str> {
    match unwrap_ts_wrappers(expr) {
        Expression::StringLiteral(lit) => lit.value.as_str(),
        Expression::TemplateLiteral(template)
            if template.expressions.is_empty() && template.quasis.len() == 1 =>
        {
            template.quasis[0].value.cooked.as_ref()?.as_str()
        }
        _ => None,
    }
}
