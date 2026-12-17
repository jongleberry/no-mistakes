use crate::idents::ident_key;
use crate::schema_state::replay::resolve::catalog_first;
use crate::schema_state::{
    ComparisonOperand, ComparisonOverload, OverloadDeclaration, SqlSchemaEventKind,
};
use crate::types::SqlSchemaFileFacts;
use sqlparser::ast::{CreateOperator, CreateTable, DataType, ObjectNamePart};
use sqlparser::keywords::Keyword;
use sqlparser::tokenizer::{Token, TokenWithSpan};
use std::collections::BTreeMap;

// sqlparser formats operator name parts as SQL, which can collapse adjacent
// quotes. Use the decoded owner from the same statement before formatting.
pub(super) fn operator_owner(tokens: &[TokenWithSpan]) -> Option<String> {
    let mut code = tokens
        .iter()
        .filter(|t| !matches!(t.token, Token::Whitespace(_)));
    for keyword in [Keyword::CREATE, Keyword::OPERATOR] {
        code.next()
            .filter(|t| matches!(&t.token, Token::Word(w) if w.keyword == keyword))?;
    }
    let owner = code.next()?;
    let Token::Word(word) = &owner.token else {
        return None;
    };
    (code.next()?.token == Token::Period).then(|| ident_key(&word.clone().into_ident(owner.span)))
}

pub(super) fn can_add_temporary_type(table: &CreateTable) -> bool {
    table.temporary
        // An unqualified CREATE can create a temporary row type when pg_temp
        // is the creation namespace, even without the TEMP keyword.
        || matches!(table.name.0.as_slice(), [name] if name.as_ident().is_some_and(|id| ident_key(id) == "text"))
        || matches!(table.name.0.as_slice(), [schema, _]
        if schema.as_ident().is_some_and(|id| ident_key(id).starts_with("pg_temp")))
}

fn operand(ty: &DataType) -> Option<(ComparisonOperand, bool)> {
    let (schema, name, needs_catalog_first) = match ty {
        DataType::Varchar(None) | DataType::CharacterVarying(None) => {
            ("pg_catalog".into(), "varchar".into(), false)
        }
        DataType::Integer(None) | DataType::Int(None) => {
            ("pg_catalog".into(), "int4".into(), false)
        }
        DataType::Text => ("pg_catalog".into(), "text".into(), true),
        DataType::Custom(name, modifiers) if modifiers.is_empty() => {
            let [schema, name] = name.0.as_slice() else {
                return None;
            };
            (
                ident_key(schema.as_ident()?),
                ident_key(name.as_ident()?),
                false,
            )
        }
        _ => return None,
    };
    Some((ComparisonOperand { schema, name }, needs_catalog_first))
}

pub(super) fn declaration(
    operator: &CreateOperator,
    owner: &str,
    symbol: &ObjectNamePart,
    order: &[usize],
) -> Option<OverloadDeclaration> {
    let (left, left_lookup) = operand(operator.left_arg.as_ref()?)?;
    let (right, right_lookup) = operand(operator.right_arg.as_ref()?)?;
    Some(OverloadDeclaration {
        order: order.to_vec(),
        signature: ComparisonOverload {
            owner: owner.into(),
            symbol: symbol.to_string(),
            left,
            right,
        },
        needs_catalog_first: left_lookup || right_lookup,
    })
}

#[derive(Clone, Default)]
pub(super) struct OrderedOverloads(BTreeMap<String, Vec<(usize, OverloadDeclaration)>>);

impl OrderedOverloads {
    pub(super) fn collect(files: &[(&str, &SqlSchemaFileFacts)]) -> Self {
        let mut declarations = Self::default();
        for (file_index, (_, file)) in files.iter().enumerate() {
            let facts = file.ddl_facts();
            let mut paths = facts
                .schema_events
                .iter()
                .filter_map(|event| match &event.kind {
                    SqlSchemaEventKind::SearchPath {
                        schemas,
                        default: false,
                        local: false,
                    } => Some((&event.source_order, catalog_first(schemas))),
                    SqlSchemaEventKind::SearchPath { .. }
                    | SqlSchemaEventKind::UnknownSearchPath { .. } => {
                        Some((&event.source_order, false))
                    }
                    _ => None,
                })
                .peekable();
            let mut text_uses_catalog = false;
            for declaration in &facts.comparison_overloads {
                while let Some((_, first)) = paths.next_if(|(order, _)| *order < &declaration.order)
                {
                    text_uses_catalog = first;
                }
                if !declaration.needs_catalog_first || text_uses_catalog {
                    declarations
                        .0
                        .entry(declaration.signature.symbol.clone())
                        .or_default()
                        .push((file_index, declaration.clone()));
                }
            }
        }
        declarations
    }

    pub(super) fn later(
        &self,
        file: usize,
        order: &[usize],
        owner: &str,
        symbol: &str,
    ) -> Vec<ComparisonOverload> {
        self.0
            .get(symbol)
            .into_iter()
            .flatten()
            // A later declaration in the first user schema cannot have hidden
            // another signature from the expression's pg_catalog-first path.
            .filter(|(_, declaration)| declaration.signature.owner == owner)
            .filter(|(at, declaration)| (*at, declaration.order.as_slice()) > (file, order))
            .map(|(_, declaration)| declaration.signature.clone())
            .collect()
    }
}
