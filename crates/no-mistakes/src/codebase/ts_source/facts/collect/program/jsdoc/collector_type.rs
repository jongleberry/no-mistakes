//! Parse individual JSDoc `import(...)` type fragments directly with `oxc`
//! (no hand-written surrounding-type rewriter).
use super::collector::{with_jsdoc_ts, Collector};
use super::{scan, JsdocSymbolImport};
use oxc_ast::ast::{Statement, TSImportType, TSImportTypeQualifier, TSType};

const TYPE_PREFIX: &str = "type T = ";
const TYPE_PREFIX_LEN: usize = TYPE_PREFIX.len();

impl Collector<'_> {
    pub(super) fn parse_type_expr(
        &mut self,
        inner: &str,
        offsets: &[usize],
        skipped_template_import: bool,
    ) {
        let mut had_gap = false;
        for &pos in offsets {
            if !self.try_leading_import_type(&inner[pos..]) {
                had_gap = true;
            }
        }
        if had_gap || skipped_template_import {
            self.push_gap(inner);
        }
    }

    fn try_leading_import_type(&mut self, tail: &str) -> bool {
        if self.try_import_type_prefix(tail) {
            return true;
        }
        let mut prefix = tail;
        while let Some(nl) = prefix.rfind('\n') {
            prefix = &prefix[..nl];
            if self.try_import_type_prefix(prefix) {
                return true;
            }
        }
        false
    }

    fn try_import_type_prefix(&mut self, tail: &str) -> bool {
        let fragment = format!("{TYPE_PREFIX}{tail}");
        let result = with_jsdoc_ts(&fragment, |program, first_diag, ok| {
            if self.try_alias_from_program(&fragment, &program.body, ok) {
                Ok(())
            } else {
                Err(first_diag)
            }
        });
        match result {
            Ok(()) => true,
            Err(Some(offset)) => self.try_cut_at_diagnostic(&fragment, offset),
            Err(None) => false,
        }
    }

    fn try_alias_from_program(&mut self, fragment: &str, body: &[Statement<'_>], ok: bool) -> bool {
        let Some(Statement::TSTypeAliasDeclaration(alias)) = body.first() else {
            return false;
        };
        let Some(imp) = leading_import_type(&alias.type_annotation) else {
            return false;
        };
        if ok {
            self.record_import_type(imp);
            return true;
        }
        let cut = imp
            .type_arguments
            .as_ref()
            .map_or(imp.span.end, |a| a.span.start) as usize;
        let cut = cut.min(fragment.len());
        cut > TYPE_PREFIX_LEN
            && fragment.is_char_boundary(cut)
            && self.try_exact_import_type(&fragment[..cut])
    }

    fn try_cut_at_diagnostic(&mut self, fragment: &str, offset: usize) -> bool {
        if !(offset > TYPE_PREFIX_LEN
            && offset < fragment.len()
            && fragment.is_char_boundary(offset))
        {
            return false;
        }
        if self.try_exact_import_type(&fragment[..offset]) {
            return true;
        }
        if fragment[offset..].starts_with('<') {
            if let Some(before_dot) = fragment[..offset].trim_end().strip_suffix('.') {
                if self.try_exact_import_type(before_dot) {
                    return true;
                }
            }
        }
        scan::first_unquoted_angle(&fragment[TYPE_PREFIX_LEN..offset])
            .is_some_and(|rel| self.try_exact_import_type(&fragment[..TYPE_PREFIX_LEN + rel]))
    }

    fn try_exact_import_type(&mut self, fragment: &str) -> bool {
        with_jsdoc_ts(fragment, |program, _, ok| {
            if !ok {
                return false;
            }
            let Some(Statement::TSTypeAliasDeclaration(alias)) = program.body.first() else {
                return false;
            };
            let Some(imp) = leading_import_type(&alias.type_annotation) else {
                return false;
            };
            self.record_import_type(imp);
            true
        })
    }

    fn record_import_type(&mut self, import: &TSImportType<'_>) {
        let source = no_mistakes_ts_facts::ast::js_literal(&import.source).into_owned();
        self.push_import(source.clone());
        let mut qualifier = import.qualifier.as_ref();
        while let Some(TSImportTypeQualifier::QualifiedName(name)) = qualifier {
            qualifier = Some(&name.left);
        }
        let imported = match qualifier {
            Some(TSImportTypeQualifier::Identifier(id)) => id.name.as_str(),
            _ => "*",
        };
        self.out.symbol_imports.push(JsdocSymbolImport {
            source,
            imported: imported.to_owned(),
            members: None,
            used_in_jsdoc: true,
        });
    }
}

pub(super) fn unwrap_leading_type<'a>(ty: &'a TSType<'a>) -> Option<&'a TSType<'a>> {
    Some(match ty {
        TSType::TSParenthesizedType(p) => &p.type_annotation,
        TSType::TSArrayType(a) => &a.element_type,
        TSType::TSUnionType(u) => u.types.first()?,
        TSType::TSIntersectionType(i) => i.types.first()?,
        TSType::TSConditionalType(c) => &c.check_type,
        TSType::JSDocNullableType(n) => &n.type_annotation,
        TSType::JSDocNonNullableType(n) => &n.type_annotation,
        _ => return None,
    })
}

fn leading_import_type<'a>(mut ty: &'a TSType<'a>) -> Option<&'a TSImportType<'a>> {
    loop {
        match ty {
            TSType::TSImportType(imp) => return Some(imp),
            TSType::TSIndexedAccessType(a) => ty = &a.object_type,
            _ => ty = unwrap_leading_type(ty)?,
        }
    }
}
