use super::{
    base_table, constrain, gather, ident_key, join_filters_right, non_full_using_columns, Expr,
    Instance, Projection, Spanned, TableFactor,
};
mod nested;
pub(super) mod rows;
pub(super) use nested::{join_changes_layout, record_using_peers};

pub(super) struct Gather<'a> {
    pub(super) instances: Vec<Instance<'a>>,
    pub(super) outputs: super::outputs::FromOutputs,
    pub(super) from_items: usize,
    pub(super) all_base: bool,
    pub(super) nested_col_aliases: Vec<String>,
    pub(super) nested_using_layout: bool,
}

impl Default for Gather<'_> {
    fn default() -> Self {
        Self {
            instances: Vec::new(),
            outputs: super::outputs::FromOutputs::default(),
            from_items: 0,
            all_base: true,
            nested_col_aliases: Vec::new(),
            nested_using_layout: false,
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct WalkScope<'a> {
    pub(super) joined: bool,
    pub(super) on: Option<&'a Expr>,
    pub(super) join_alias: Option<&'a sqlparser::ast::Ident>,
    pub(super) join_has_column_aliases: bool,
}

impl<'a> WalkScope<'a> {
    pub(super) const fn new(joined: bool, on: Option<&'a Expr>) -> Self {
        Self {
            joined,
            on,
            join_alias: None,
            join_has_column_aliases: false,
        }
    }
}

pub(super) fn walk_relation<'a>(
    factor: &'a TableFactor,
    scope: WalkScope<'a>,
    ctes: &[String],
    gathered: &mut Gather<'a>,
    projection: &impl Projection,
) {
    let WalkScope {
        joined,
        on,
        join_alias,
        join_has_column_aliases,
    } = scope;
    projection.inspect_factor(factor);
    match factor {
        TableFactor::Table {
            name, alias, args, ..
        } => {
            gathered.from_items += 1;
            if args.is_some() {
                gathered.all_base = false;
                gathered.outputs.factor(factor);
                return;
            }
            let Some(table) = base_table(name, ctes) else {
                gathered.all_base = false;
                gathered.outputs.factor(factor);
                return;
            };
            let column_aliases: Vec<_> = alias
                .iter()
                .flat_map(|alias| alias.columns.iter().map(|column| ident_key(&column.name)))
                .collect();
            let index = gathered.instances.len();
            gathered.instances.push(Instance {
                table: projection.relation_name(name, table),
                alias: alias.as_ref().map(|alias| ident_key(&alias.name)),
                column_aliases: column_aliases.clone(),
                line: name.span().start.line as usize,
                local_on: on.filter(|_| joined).into_iter().collect(),
                row_pairs: Vec::new(),
                extra_on: Vec::new(),
                outer_alias_hidden: false,
                outer_join_alias: join_alias.map(ident_key),
                outer_join_members: Vec::new(),
                outer_join_all_base: false,
                outer_join_has_column_aliases: join_has_column_aliases,
                null_join_columns: None,
                outer_join_column_aliases: None,
                using_merged_peers: std::collections::BTreeMap::new(),
            });
            gathered.outputs.base(index, &column_aliases);
        }
        TableFactor::NestedJoin {
            table_with_joins,
            alias,
        } => nested::walk_nested(
            table_with_joins,
            alias.as_ref(),
            scope,
            ctes,
            gathered,
            projection,
        ),
        _ => {
            gathered.from_items += 1;
            gathered.all_base = false;
            gathered.outputs.factor(factor);
        }
    }
}

fn record_nested_on<'a>(
    instances: &mut [Instance<'a>],
    start: usize,
    right: usize,
    op: &'a sqlparser::ast::JoinOperator,
    projection: &impl super::Projection,
) {
    rows::record(instances, start, right, op, projection);
    if super::join_filters_left(op) {
        if let Some(on) = super::super::select::join_expr(op) {
            // The enclosing alias takes effect only after its ON clauses.
            for instance in &mut instances[start..right] {
                if !instance.outer_alias_hidden {
                    instance.local_on.push(on);
                } else {
                    nested_conjunct(instance, on);
                }
            }
        }
    }
}

// Retain only independent conjuncts. A peer expression can be a
// lateral copy of this same column, even when its qualifier differs.
fn nested_conjunct<'a>(instance: &mut Instance<'a>, expr: &'a Expr) {
    use crate::idents::unwrap_expr;
    use sqlparser::ast::{BinaryOperator, Value};
    let parameter = |e: &Expr| matches!(unwrap_expr(e), Expr::Value(v) if matches!(v.value, Value::Placeholder(_)));
    match unwrap_expr(expr) {
        Expr::BinaryOp {
            op: BinaryOperator::And,
            left,
            right,
        } => {
            nested_conjunct(instance, left);
            nested_conjunct(instance, right);
        }
        Expr::IsNull(_) => record_visible_on(instance, expr),
        Expr::BinaryOp { left, right, .. } if !instance.outer_join_has_column_aliases => {
            let column = if parameter(right) {
                left
            } else if parameter(left) {
                right
            } else {
                return;
            };
            if matches!(unwrap_expr(column), Expr::CompoundIdentifier(parts) if parts.len() == 2) {
                let mut scope = visible_on(instance, expr);
                scope.requires_plain_layout = true;
                instance.extra_on.push(scope);
            }
        }
        _ => {}
    }
}

// Capture the current alias before an enclosing join replaces its members.
pub(super) fn record_visible_on<'a>(instance: &mut Instance<'a>, on: &'a sqlparser::ast::Expr) {
    instance.extra_on.push(visible_on(instance, on));
}

fn visible_on<'a>(instance: &Instance<'a>, on: &'a Expr) -> constrain::ExtraOn<'a> {
    constrain::ExtraOn {
        requires_plain_layout: false,
        expr: on,
        alias_hidden: instance.outer_alias_hidden,
        join_alias: instance.outer_join_alias.clone(),
        join_members: instance.outer_join_members.clone(),
        join_all_base: instance.outer_join_all_base,
        join_has_column_aliases: instance.outer_join_has_column_aliases,
    }
}
