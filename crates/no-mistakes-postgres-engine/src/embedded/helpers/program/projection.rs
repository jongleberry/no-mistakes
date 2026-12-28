use super::{Expr, Program, Stmt};

impl Program {
    /// A single trusted template can read fields without handing the object
    /// to another call. Defaults and additional statements can run user code.
    pub fn projects_sql_fields(&self) -> bool {
        let [param] = self.params.as_slice() else {
            return false;
        };
        let [Stmt::Return(Some(Expr::Sql(_, slots, _)), _)] = self.body.as_slice() else {
            return false;
        };
        if param.default.is_some() {
            return false;
        }
        match &param.fields {
            Some(fields) => {
                fields.iter().all(|field| field.default.is_none())
                    && slots.iter().all(|(slot, _)| {
                        matches!(slot, Expr::Ident(id) if fields.iter().any(|field| &field.name == id))
                    })
            }
            None => slots.iter().all(|(slot, _)| {
                matches!(slot, Expr::Member(base, _) if matches!(base.as_ref(), Expr::Ident(id) if id == &param.name))
            }),
        }
    }
}
