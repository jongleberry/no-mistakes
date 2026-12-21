use no_mistakes_postgres_sql::{erased_visit_mut::VisitMutErased, idents::ident_key};
use sqlparser::ast::{
    Expr, FunctionArguments, Ident, ObjectName, ObjectNamePart, Query, Select, SelectItem,
    Statement, VisitorMut,
};
use std::collections::{BTreeMap, BTreeSet};
use std::ops::ControlFlow;

pub(super) fn normalize(
    statements: &mut [Statement],
    schema: &str,
    pg_catalog_relations: Option<&BTreeSet<String>>,
) {
    let mut relations = StripSchema::new(schema, pg_catalog_relations);
    for statement in statements {
        let _: ControlFlow<()> = statement.visit_mut_erased(&mut relations);
    }
}

struct Scope {
    bindings: BTreeSet<String>,
    definitions: BTreeMap<usize, String>,
}

struct StripSchema<'a> {
    schema: &'a str,
    pg_catalog_relations: Option<&'a BTreeSet<String>>,
    cte_scopes: Vec<Scope>,
    keyword_expression: bool,
}

impl<'a> StripSchema<'a> {
    fn new(schema: &'a str, pg_catalog_relations: Option<&'a BTreeSet<String>>) -> Self {
        Self {
            schema,
            pg_catalog_relations,
            cte_scopes: Vec::new(),
            keyword_expression: false,
        }
    }

    fn can_strip(&self, name: &ObjectName) -> bool {
        let schema_matches = matches!(&name.0[0], ObjectNamePart::Identifier(ident) if ident_key(ident) == self.schema);
        let bare = match &name.0[1] {
            ObjectNamePart::Identifier(ident) => ident_key(ident),
            _ => return false,
        };
        schema_matches
            && !self.is_pg_catalog_relation(&bare)
            && !self
                .cte_scopes
                .iter()
                .any(|scope| scope.bindings.contains(&bare))
    }

    fn is_pg_catalog_relation(&self, name: &str) -> bool {
        self.pg_catalog_relations.map_or_else(
            || matches!(name, "pg_class" | "pg_inherits" | "pg_pltemplate"),
            |relations| relations.contains(name),
        )
    }
}

impl VisitorMut for StripSchema<'_> {
    type Break = ();

    fn pre_visit_query(&mut self, query: &mut Query) -> ControlFlow<()> {
        let definitions: BTreeMap<_, _> = query
            .with
            .iter()
            .flat_map(|with| &with.cte_tables)
            .map(|cte| {
                (
                    std::ptr::from_ref::<Query>(cte.query.as_ref()) as usize,
                    ident_key(&cte.alias.name),
                )
            })
            .collect();
        let mut bindings = BTreeSet::new();
        if query.with.as_ref().is_some_and(|with| with.recursive) {
            bindings.extend(definitions.values().cloned());
        }
        self.cte_scopes.push(Scope {
            bindings,
            definitions,
        });
        ControlFlow::Continue(())
    }

    fn post_visit_query(&mut self, query: &mut Query) -> ControlFlow<()> {
        self.cte_scopes.pop();
        if let Some(parent) = self.cte_scopes.last_mut() {
            if let Some(name) = parent
                .definitions
                .get(&(std::ptr::from_ref::<Query>(query) as usize))
                .cloned()
            {
                parent.bindings.insert(name);
            }
        }
        ControlFlow::Continue(())
    }

    fn pre_visit_select(&mut self, select: &mut Select) -> ControlFlow<()> {
        let projection = std::mem::take(&mut select.projection);
        select.projection = projection.into_iter().map(normalize_select_item).collect();
        ControlFlow::Continue(())
    }

    fn pre_visit_expr(&mut self, expr: &mut Expr) -> ControlFlow<()> {
        // sqlparser represents SQL value expressions as either a bare identifier
        // or a function without parentheses. Both render as a single name.
        self.keyword_expression = match expr {
            Expr::Identifier(ident) => is_keyword(ident),
            Expr::Function(function) => matches!(function.args, FunctionArguments::None),
            _ => false,
        };
        ControlFlow::Continue(())
    }

    fn pre_visit_ident(&mut self, ident: &mut Ident) -> ControlFlow<()> {
        if ident.quote_style.is_none() {
            ident.value.make_ascii_lowercase();
            if !self.keyword_expression {
                ident.quote_style = Some('"');
            }
        }
        self.keyword_expression = false;
        ControlFlow::Continue(())
    }

    fn pre_visit_relation(&mut self, name: &mut ObjectName) -> ControlFlow<()> {
        if name.0.len() == 2 && self.can_strip(name) {
            name.0.remove(0);
        }
        ControlFlow::Continue(())
    }
}

fn normalize_select_item(item: SelectItem) -> SelectItem {
    match item {
        SelectItem::ExprWithAlias { expr, alias } if redundant_alias(&expr, &alias) => {
            SelectItem::UnnamedExpr(expr)
        }
        item => item,
    }
}

fn redundant_alias(expr: &Expr, alias: &Ident) -> bool {
    let column = match expr {
        Expr::Identifier(ident) => Some(ident),
        Expr::CompoundIdentifier(parts) => parts.last(),
        Expr::Function(function) if matches!(function.args, FunctionArguments::None) => {
            return no_mistakes_postgres_sql::implicit_output_label(expr) == Some(ident_key(alias));
        }
        _ => None,
    };
    column.is_some_and(|column| ident_key(column) == ident_key(alias))
}

// SYSTEM_USER can still be a column on supported pre-16 servers. Saved
// catalogs carry no server version, so retain its ordinary identifier handling.
pub(super) fn is_keyword(ident: &Ident) -> bool {
    ident.quote_style.is_none()
        && ["current_schema", "current_role"]
            .iter()
            .any(|name| ident.value.eq_ignore_ascii_case(name))
}
