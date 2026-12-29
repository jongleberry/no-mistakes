use super::options::TrustedSqlTag;
use super::scoped_bindings::from_configured_module;
use super::EmbeddedSqlKind;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{Expression, IdentifierReference};
use std::collections::HashSet;

pub(in crate::embedded) mod fragments;
mod path;
mod raw;
use fragments::interpolates_sql_fragment;
pub(crate) use path::{local_members, static_tag, unchanged};
use raw::is_string_raw_tag;
pub use raw::is_string_raw_tag_spelling;
pub(in crate::embedded) use raw::quasi_text;

/// Local names of configured parameterized SQL tags, plus lexical bindings
/// that hold a SQL fragment (see [`fragments::collect_fragment_bindings`]).
#[derive(Default)]
pub struct SqlTagNames {
    /// Default imports from `sql-template-strings`, or configured named
    /// `trustedSqlTags` imports, under the file's local names.
    imported: HashSet<String>,
    member_roots: HashSet<String>,
    /// A relative import or SQL module export may produce a fragment when
    /// tagged. This never grants trust to read its template as SQL.
    pub(in crate::embedded) possible_tags: HashSet<String>,
    shadows_string: bool,
    raw: HashSet<String>,
    template_strings: HashSet<String>,
    fragments: fragments::FragmentBindings,
}

impl SqlTagNames {
    pub(crate) fn insert_imported(&mut self, name: String) {
        self.shadows_string |= name == "String" || name.starts_with("String.");
        if let Some((root, _)) = name.split_once('.') {
            self.member_roots.insert(root.to_owned());
        }
        self.imported.insert(name);
    }
    // A namespace identifies possible fragment sources, never a trusted tag.
    pub(crate) fn record_namespace(&mut self, local: &str, source: &str, tags: &[TrustedSqlTag]) {
        for tag in tags {
            if !tag.module.is_empty() && from_configured_module(source, &tag.module) {
                let root = tag.name.split('.').next().unwrap_or_default();
                self.member_roots.insert(format!("{local}.{root}"));
            }
        }
    }

    pub(crate) fn insert_template_strings(&mut self, name: String) {
        self.template_strings.insert(name.clone());
        self.insert_imported(name);
    }
    pub(crate) fn raw(&self, tag: &Expression<'_>) -> bool {
        matches!(unwrap_ts_wrappers(tag), Expression::Identifier(name) if self.raw.contains(name.name.as_str()))
    }
    pub(crate) fn insert_raw(&mut self, name: String) {
        self.raw.insert(name.clone());
        self.template_strings.remove(&name);
        self.insert_imported(name);
    }
    pub(crate) fn parameterizes_all(&self, tag: &Expression<'_>) -> bool {
        matches!(unwrap_ts_wrappers(tag), Expression::Identifier(name)
            if self.template_strings.contains(name.name.as_str()))
    }

    /// Whether some tag of the file may write a fragment into the text.
    pub(in crate::embedded) fn writes_fragments(&self) -> bool {
        !self.imported.is_subset(&self.template_strings)
    }

    /// Records fragment bindings once every trusted import is known.
    pub(crate) fn collect_fragments(
        &mut self,
        program: &oxc_ast::ast::Program<'_>,
        sql_statement_types: &HashSet<String>,
        member_candidate: bool,
    ) {
        if self.imported.iter().any(|name| name.contains('.')) {
            let writes = crate::query_annotation::trust::tag_writes(program);
            self.imported
                .retain(|name| !name.contains('.') || unchanged(name, &writes));
        }
        if member_candidate
            || !self.imported.is_empty()
            || !sql_statement_types.is_empty()
            || program.source_text.contains("${")
        {
            self.fragments =
                fragments::collect_fragment_bindings(program, self, sql_statement_types);
        }
    }

    /// Whether a hole reads an imported name directly. When the tag may
    /// splice it, static helper recovery cannot tell whether that name is a
    /// scalar or a fragment; the helper program resolves it across modules instead.
    pub(in crate::embedded) fn is_imported_hole(&self, expr: &Expression<'_>) -> bool {
        self.fragments.is_imported(expr)
    }

    pub(in crate::embedded) fn shared_builder(&self, at: u32) -> bool {
        self.fragments.shared_builder(at)
    }
    pub(in crate::embedded) fn module_text(
        &self,
        at: u32,
    ) -> Option<&crate::embedded::walk::resolve::functions::provenance::RecoveredSql> {
        self.fragments.module_text(at)
    }

    /// Whether the name is a `const` of a number, text or boolean.
    pub(crate) fn is_plain_constant(&self, name: &IdentifierReference<'_>) -> bool {
        self.fragments.is_plain(name)
    }

    pub(crate) fn contains(&self, name: &str) -> bool {
        self.imported.contains(name)
    }
}

/// `is_shadowed` reports whether a name is currently bound to something
/// other than a configured SQL tag, such as a parameter that rebinds an
/// imported tag. Spelling alone never trusts a caller-controlled function.
///
/// Trust requires the exact local identifier or static member path recorded
/// for an imported tag. A named import may be renamed locally. Configuring
/// a member does not trust its root or sibling members as tags.
/// Its template stays unanalyzable and the call remains a candidate.
/// A configured tag parameterizes interpolated values instead of splicing
/// them into the text. Nothing else — `String.raw` included — offers that
/// guarantee, so any other tag with interpolations is untrusted.
///
/// A configured tag is also untrusted when an interpolation splices another
/// SQL fragment the file itself holds (a nested trusted template, a call on
/// the tag such as `sql.raw(...)`, a fragment binding, or a conditional
/// choosing one): the quasi text would read that fragment as a bind value.
/// An imported hole instead keeps a projection marker in the text, so the
/// exporting module decides whether it is a fragment or a bound value.
/// `sql-template-strings` always binds interpolations, including SQL-looking
/// values, so it does not use this fragment-splicing classification.
///
/// A tagged template with zero interpolated values is still untrusted unless
/// the tag is one of those configured bindings or the built-in `String.raw`.
/// A local helper spelled `sql` can ignore its template argument, so its
/// quasi text is not the statement.
pub(super) fn interpolating_untrusted_tag(
    expr: &Expression<'_>,
    is_shadowed: &mut impl FnMut(&str) -> bool,
    imported_sql_tags: &SqlTagNames,
) -> bool {
    let Expression::TaggedTemplateExpression(tagged) = unwrap_ts_wrappers(expr) else {
        return false;
    };
    if tagged.quasi.expressions.is_empty() {
        return !is_sql_tag(&tagged.tag, is_shadowed, imported_sql_tags)
            && (imported_sql_tags.shadows_string || !is_string_raw_tag(&tagged.tag, is_shadowed));
    }
    !is_sql_tag(&tagged.tag, is_shadowed, imported_sql_tags)
        || imported_sql_tags.raw(&tagged.tag)
        || !imported_sql_tags.parameterizes_all(&tagged.tag)
            && interpolates_sql_fragment(&tagged.quasi, is_shadowed, imported_sql_tags)
}

pub(super) fn kind_for_const(sql: String, is_const: bool) -> (Option<String>, EmbeddedSqlKind) {
    if is_const {
        (Some(sql), EmbeddedSqlKind::ImmutableLocal)
    } else {
        (Some(sql), EmbeddedSqlKind::Dynamic)
    }
}

pub(in crate::embedded) fn is_sql_tag(
    tag: &Expression<'_>,
    is_shadowed: &mut impl FnMut(&str) -> bool,
    imported_sql_tags: &SqlTagNames,
) -> bool {
    static_tag(tag).is_some_and(|(root, path)| {
        !is_shadowed(root.name.as_str()) && imported_sql_tags.contains(&path)
    })
}

/// Whether `imported` from `source` is a configured parameterized tag.
///
/// A named import only: the caller records the local binding. An empty
/// module or name matches nothing, so it cannot widen to every import.
pub fn matches_trusted_sql_import(source: &str, imported: &str, tags: &[TrustedSqlTag]) -> bool {
    tags.iter()
        .any(|tag| trusted_named_tag(source, imported, tag))
}

fn trusted_named_tag(source: &str, imported: &str, tag: &TrustedSqlTag) -> bool {
    !tag.module.is_empty()
        && !tag.name.is_empty()
        && tag.name == imported
        && from_configured_module(source, &tag.module)
}
