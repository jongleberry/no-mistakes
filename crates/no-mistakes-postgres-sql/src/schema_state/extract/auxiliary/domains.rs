use super::{qualified_name, Event};
use crate::schema_state::pg_type::{format_pg_type, lookup_name};
use sqlparser::ast::{DropBehavior, Statement};

pub(super) fn extract(statement: &Statement) -> Option<Event> {
    match statement {
        Statement::CreateDomain(domain) => {
            qualified_name(&domain.name).map(|name| Event::CreateDomain {
                conditional: false,
                name,
                base_type: format_pg_type(&domain.data_type),
                base: lookup_name(&domain.data_type),
            })
        }
        Statement::DropDomain(domain) => {
            qualified_name(&domain.name).map(|name| Event::DropDomain {
                name,
                cascade: domain.drop_behavior == Some(DropBehavior::Cascade),
                conditional: false,
            })
        }
        _ => None,
    }
}
