//! Lower one immutable string lookup inside a returned SQL template to
//! strict key comparisons. Missing or open keys reach the opaque fallback.
use super::{ast, Arc, Expr, Expression, FxHashMap, HelperProgram, Statement, Stmt, Values};
use crate::embedded::walk::resolve::functions::provenance::RecoveredSql;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;

pub(super) fn read(body: &ast::FunctionBody<'_>, name: &str) -> Option<u32> {
    let [Statement::ReturnStatement(ret)] = body.statements.as_slice() else {
        return None;
    };
    let Expression::TemplateLiteral(template) = ret.argument.as_ref()? else {
        return None;
    };
    let [Expression::ComputedMemberExpression(member)] = template.expressions.as_slice() else {
        return None;
    };
    let Expression::Identifier(id) = &member.object else {
        return None;
    };
    (!member.optional && id.name == name).then_some(id.span.start)
}

pub(super) fn install(
    module: &ast::Program<'_>,
    source: &str,
    programs: &mut FxHashMap<String, Arc<HelperProgram>>,
) {
    let mut records = FxHashMap::default();
    for program in programs.values_mut() {
        let [Stmt::Return(Some(Expr::Template(_, holes)), _)] = program.body.as_slice() else {
            continue;
        };
        let [(Expr::ComputedMember(base, key), _)] = holes.as_slice() else {
            continue;
        };
        let (Expr::Ident(name), Expr::Ident(param)) = (base.as_ref(), key.as_ref()) else {
            continue;
        };
        if program
            .params
            .iter()
            .any(|p| p.name == *name || p.fields.is_some())
            || !program.params.iter().any(|p| p.name == *param)
        {
            continue;
        }
        let Some(entries) = records
            .entry(name.clone())
            .or_insert_with(|| record(module, source, name))
        else {
            continue;
        };
        let mut selection = Expr::Opaque;
        for (label, value) in entries.iter() {
            let mut literal = value.clone();
            literal.sql = label.clone();
            literal.origins = vec![0; label.len()];
            literal.positions.clear();
            let test = Expr::Eq(key.clone(), Box::new(Expr::Lit(literal)), true, false);
            selection = Expr::Cond(
                Box::new(test),
                Box::new(Expr::Lit(value.clone())),
                Box::new(selection),
            );
        }
        if let [Stmt::Return(Some(Expr::Template(_, holes)), _)] =
            Arc::make_mut(program).body.as_mut_slice()
        {
            holes[0].0 = selection;
        }
    }
}

fn record(
    module: &ast::Program<'_>,
    source: &str,
    name: &str,
) -> Option<Vec<(String, RecoveredSql)>> {
    let (_, init) = module
        .body
        .iter()
        .filter_map(super::module_const)
        .find(|(key, _)| *key == name)?;
    let Expression::ObjectExpression(object) = unwrap_ts_wrappers(init) else {
        return None;
    };
    let Values::Strings(values) = super::records::record_values(object, source)? else {
        return None;
    };
    (!super::exported(module, name) && super::refs::references_allowed(module, name))
        .then_some(values)
}
