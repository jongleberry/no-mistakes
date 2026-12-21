use crate::erased_visit_fn::visit_expressions;
use crate::schema_state::{
    oid_literals, pg_type::format_function_type, regclass, SqlQualifiedName, SqlSchemaFunctionRef,
};
use sqlparser::ast::{CreateFunction, CreateFunctionBody, DataType, Expr, Value};
use std::collections::BTreeSet;
use std::ops::ControlFlow;

pub(in crate::schema_state::extract::auxiliary) struct Dependencies {
    pub(in crate::schema_state::extract::auxiliary) types: Vec<String>,
    pub(in crate::schema_state::extract::auxiliary) type_names: BTreeSet<SqlQualifiedName>,
    pub(in crate::schema_state::extract::auxiliary) relations: Vec<SqlQualifiedName>,
    pub(in crate::schema_state::extract::auxiliary) routines: Vec<SqlSchemaFunctionRef>,
    pub(in crate::schema_state::extract::auxiliary) routines_incomplete: bool,
}

pub(in crate::schema_state::extract::auxiliary) fn dependencies(
    function: &CreateFunction,
) -> Dependencies {
    let mut types = BTreeSet::new();
    let mut type_names = BTreeSet::new();
    let mut relations = BTreeSet::new();
    let mut routines = Vec::new();
    let mut routines_incomplete = false;
    let mut collect = |node: &Expr| -> ControlFlow<()> {
        if let Some(reference) = regclass::reference(node) {
            if let regclass::Reference::Name(relation) = reference {
                relations.insert(relation);
            }
            return ControlFlow::Continue(());
        }
        for (type_name, signature) in [("regprocedure", true), ("regproc", false)] {
            let Some(literal) = oid_literals::literal(node, type_name) else {
                continue;
            };
            if matches!(literal.value, Value::Null)
                || matches!(literal.clone().into_string().as_deref(), Some("-" | "0"))
            {
                return ControlFlow::Continue(());
            }
            let named = if signature {
                oid_literals::routine_name(literal)
            } else {
                oid_literals::regproc_name(literal).map(|name| (name, false))
            };
            if let Some((name, zero_args)) = named {
                let argument_types = (zero_args
                    && oid_literals::explicitly_catalog_qualified(node, type_name))
                .then(Vec::new);
                routines.push(SqlSchemaFunctionRef {
                    name,
                    argument_types,
                    count_star: false,
                    argument_count: None,
                    unsupported_count_syntax: false,
                });
            } else {
                routines_incomplete = true;
            }
            return ControlFlow::Continue(());
        }
        if let Some(data_type) = oid_literals::regtype_literal(node) {
            types.insert(format_function_type(&data_type));
            type_names.extend(crate::schema_state::pg_type::lookup_name(&data_type));
            return ControlFlow::Continue(());
        }
        let data_type = match node {
            Expr::Cast { data_type, .. } => data_type,
            Expr::TypedString(typed_literal) => &typed_literal.data_type,
            _ => return ControlFlow::Continue(()),
        };
        let mut element = data_type;
        while let Some(nested) = crate::schema_state::pg_type::array_element(element) {
            element = nested;
        }
        type_names.extend(crate::schema_state::pg_type::lookup_name(data_type));
        if matches!(element, DataType::Custom(..)) {
            types.insert(format_function_type(data_type));
        }
        ControlFlow::Continue(())
    };
    if let Some(body @ (CreateFunctionBody::Return(_) | CreateFunctionBody::BeginAtomic(_))) =
        function.function_body.as_ref()
    {
        let _ = visit_expressions(body, &mut collect);
    }
    for default in function
        .args
        .iter()
        .flatten()
        .filter_map(|arg| arg.default_expr.as_ref())
    {
        let _ = visit_expressions(default, &mut collect);
    }
    Dependencies {
        types: types.into_iter().collect(),
        type_names,
        relations: relations.into_iter().collect(),
        routines,
        routines_incomplete,
    }
}
