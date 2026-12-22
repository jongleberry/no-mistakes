//! Nested ternary trees whose conditions compare fields of a single closed
//! domain against string literals, producing one SQL fragment per row.
use super::super::piece;
use super::{DomainColumn, Recovered, ScopeVisitor};
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{BinaryOperator, ConditionalExpression, Expression};

const MAX_BRANCH_DEPTH: u8 = 16;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Branch {
    Leaf(Recovered),
    Test {
        column_index: usize,
        key: String,
        equal: bool,
        yes: Box<Branch>,
        no: Box<Branch>,
    },
}

impl Branch {
    pub(super) fn eval(&self, columns: &[DomainColumn], member: usize) -> &Recovered {
        match self {
            Self::Leaf(fragment) => fragment,
            Self::Test {
                column_index,
                key,
                equal,
                yes,
                no,
            } => {
                let value = &columns[*column_index].values[member];
                if (value == key) == *equal {
                    yes.eval(columns, member)
                } else {
                    no.eval(columns, member)
                }
            }
        }
    }
}

pub(super) fn parse_branch(
    visitor: &ScopeVisitor<'_>,
    cond: &ConditionalExpression<'_>,
) -> Option<(u32, Vec<DomainColumn>, Branch)> {
    let mut domain_id = None;
    let mut columns = Vec::new();
    let branch = parse_node(
        visitor,
        cond,
        &mut domain_id,
        &mut columns,
        MAX_BRANCH_DEPTH,
    )?;
    Some((domain_id?, columns, branch))
}

fn parse_node(
    visitor: &ScopeVisitor<'_>,
    cond: &ConditionalExpression<'_>,
    domain_id: &mut Option<u32>,
    columns: &mut Vec<DomainColumn>,
    depth: u8,
) -> Option<Branch> {
    let depth = depth.checked_sub(1)?;
    let Expression::BinaryExpression(binary) = unwrap_ts_wrappers(&cond.test) else {
        return None;
    };
    if !matches!(
        binary.operator,
        BinaryOperator::StrictEquality | BinaryOperator::StrictInequality
    ) {
        return None;
    }
    let (target, key) = match (string_text(&binary.left), string_text(&binary.right)) {
        (None, Some(key)) => (&binary.left, key),
        (Some(key), None) => (&binary.right, key),
        _ => return None,
    };
    let (id, column) = super::resolve_domain_column(visitor, target)?;
    if let Some(existing) = *domain_id {
        if existing != id {
            return None;
        }
    } else {
        *domain_id = Some(id);
    }
    let column_index = if let Some(index) = columns.iter().position(|c| c == &column) {
        index
    } else {
        columns.push(column);
        columns.len() - 1
    };
    let yes = parse_arm(visitor, &cond.consequent, domain_id, columns, depth)?;
    let no = parse_arm(visitor, &cond.alternate, domain_id, columns, depth)?;
    Some(Branch::Test {
        column_index,
        key,
        equal: binary.operator == BinaryOperator::StrictEquality,
        yes: Box::new(yes),
        no: Box::new(no),
    })
}

fn parse_arm(
    visitor: &ScopeVisitor<'_>,
    expr: &Expression<'_>,
    domain_id: &mut Option<u32>,
    columns: &mut Vec<DomainColumn>,
    depth: u8,
) -> Option<Branch> {
    match unwrap_ts_wrappers(expr) {
        Expression::ConditionalExpression(nested) => {
            parse_node(visitor, nested, domain_id, columns, depth)
        }
        Expression::StringLiteral(literal) => {
            let value = literal.value.as_str()?;
            if value.contains('\0') || crate::embedded::helpers::sentinel::contains(value) {
                return None;
            }
            let mut part = piece::member(visitor, Some(&literal.span), 0, value);
            part.sql = value.to_owned();
            Some(Branch::Leaf(part))
        }
        Expression::TemplateLiteral(template) if template.expressions.is_empty() => {
            let quasi = &template.quasis[0];
            let value = quasi.value.cooked?.as_str()?;
            if value.contains('\0') || crate::embedded::helpers::sentinel::contains(value) {
                return None;
            }
            let mut part = piece::quasi(visitor, quasi);
            part.fragment = false;
            Some(Branch::Leaf(part))
        }
        _ => None,
    }
}

fn string_text(expr: &Expression<'_>) -> Option<String> {
    let Expression::StringLiteral(lit) = unwrap_ts_wrappers(expr) else {
        return None;
    };
    Some(lit.value.as_str()?.to_owned())
}
