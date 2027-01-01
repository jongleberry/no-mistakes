use oxc_ast::ast::{Declaration, FunctionBody, Program, Statement};
use oxc_span::Span;
use std::cell::OnceCell;
use std::collections::BTreeMap;
use std::rc::Rc;

mod declarations;

/// Keep the declaring module even when a project entry filters the callable
/// bodies. Missing bodies alone cannot establish that a name is external.
#[derive(Clone)]
pub(in crate::integration_tests::test_config) struct FnMap<'a> {
    declarations: Rc<OnceCell<BTreeMap<String, Option<Span>>>>,
    program: &'a Program<'a>,
    bodies: BTreeMap<String, &'a FunctionBody<'a>>,
    non_sync: std::collections::BTreeSet<u32>,
}

impl<'a> std::ops::Deref for FnMap<'a> {
    type Target = BTreeMap<String, &'a FunctionBody<'a>>;

    fn deref(&self) -> &Self::Target {
        &self.bodies
    }
}

impl FnMap<'_> {
    pub(in crate::integration_tests::test_config) fn declarations(
        &self,
    ) -> &BTreeMap<String, Option<Span>> {
        self.declarations
            .get_or_init(|| declarations::collect(self.program))
    }

    pub(in crate::integration_tests::test_config) fn remove(&mut self, name: &str) {
        self.bodies.remove(name);
    }

    pub(in crate::integration_tests::test_config) fn is_non_sync(
        &self,
        body: &FunctionBody<'_>,
    ) -> bool {
        self.non_sync.contains(&body.span.start)
    }
}

pub(in crate::integration_tests::test_config) fn top_level_function_bodies<'a>(
    program: &'a Program<'a>,
) -> FnMap<'a> {
    collect(program, false)
}

pub(in crate::integration_tests::test_config) fn parameterless_functions<'a>(
    program: &'a Program<'a>,
) -> FnMap<'a> {
    collect(program, true)
}

fn collect<'a>(program: &'a Program<'a>, require_empty: bool) -> FnMap<'a> {
    let accepts = empty_call_check(program);
    let mut bodies = BTreeMap::new();
    let mut non_sync = std::collections::BTreeSet::new();
    for statement in &program.body {
        let function = match statement {
            Statement::FunctionDeclaration(function) => function,
            Statement::ExportDeclaration(export) => match &export.declaration {
                Declaration::FunctionDeclaration(function) => function,
                _ => continue,
            },
            _ => continue,
        };
        let (Some(id), Some(body)) = (&function.id, &function.body) else {
            continue;
        };
        // A later implementation replaces the previous one even when its
        // parameters prevent static recovery. Bodyless overloads do not.
        if require_empty && !accepts(&function.params) {
            bodies.remove(id.name.as_str());
        } else {
            if function.r#async || function.generator {
                non_sync.insert(body.span.start);
            }
            bodies.insert(id.name.to_string(), body.as_ref());
        }
    }
    FnMap {
        program,
        bodies,
        non_sync,
        declarations: Rc::default(),
    }
}

// The runner calls these helpers without arguments. A default still executes,
// even when its binding has no references, so only admit inert literals.
pub(in crate::integration_tests::test_config) fn empty_call_check<'a>(
    program: &'a Program<'a>,
) -> impl Fn(&oxc_ast::ast::FormalParameters<'_>) -> bool + 'a {
    let semantic = std::cell::OnceCell::new();
    move |params| {
        use oxc_ast::ast::{BindingPattern, Expression, ObjectPropertyKind};
        if params.rest.is_some() {
            return false;
        }
        if params.items.is_empty() {
            return true;
        }
        let semantic =
            semantic.get_or_init(|| oxc_semantic::SemanticBuilder::new().build(program).semantic);
        let unused = |pattern: &BindingPattern<'_>| {
            matches!(pattern, BindingPattern::BindingIdentifier(id)
            if id.symbol_id.get().is_some_and(|s| semantic.scoping().symbol_is_unused(s)))
        };
        let literal = |value: &Expression<'_>| {
            matches!(
                value.get_inner_expression(),
                Expression::StringLiteral(_)
                    | Expression::NumericLiteral(_)
                    | Expression::BooleanLiteral(_)
                    | Expression::NullLiteral(_)
            )
        };
        params.items.iter().all(|param| {
            let default = param.initializer.as_deref();
            match &param.pattern {
                BindingPattern::BindingIdentifier(_) => {
                    unused(&param.pattern) && default.map_or(param.optional, literal)
                }
                BindingPattern::ObjectPattern(pattern) => {
                    pattern.rest.is_none()
                        && pattern
                            .properties
                            .iter()
                            .all(|p| !p.key.is_computed() && unused(&p.value))
                        && matches!(default, Some(Expression::ObjectExpression(obj))
                        if obj.properties.iter().all(|p| matches!(p,
                            ObjectPropertyKind::ObjectProperty(data)
                            if !data.key.is_computed() && literal(&data.value))))
                }
                _ => false,
            }
        })
    }
}

pub(in crate::integration_tests::test_config) fn filter_helpers<'a>(
    program: &'a Program<'a>,
    bindings: &mut super::ExprMap<'a>,
) {
    use oxc_ast::ast::Expression;
    let accepts = empty_call_check(program);
    bindings.retain(|_, expr| match expr.get_inner_expression() {
        Expression::ArrowFunctionExpression(f) => accepts(&f.params),
        Expression::FunctionExpression(f) => accepts(&f.params),
        _ => true,
    });
}

pub(super) fn imported_scope<'a>(
    program: &'a Program<'a>,
    path: &std::path::Path,
    playwright: bool,
) -> (
    super::ExprMap<'a>,
    FnMap<'a>,
    std::collections::BTreeSet<String>,
) {
    use crate::integration_tests::test_config::shared;
    let mut bindings = shared::top_level_object_bindings(program);
    if !playwright {
        return (
            bindings,
            top_level_function_bodies(program),
            shared::reassigned_program_names(program),
        );
    }
    let mut written = shared::reassigned_program_names(program);
    let original = bindings.clone();
    // An opaque call can mutate an array but only receives a copy of a primitive.
    // Direct writes include initialized redeclarations, even for string literals.
    crate::playwright::playwright_config::filter_runner_bindings(
        program,
        &mut bindings,
        path,
        None,
        |name, direct| direct || !super::context::is_stable_primitive(name, &original, &written),
    );
    written.extend(
        original
            .into_keys()
            .filter(|name| !bindings.contains_key(name)),
    );
    filter_helpers(program, &mut bindings);
    let mut functions = parameterless_functions(program);
    functions.bodies.retain(|name, _| !written.contains(name));
    (bindings, functions, written)
}
