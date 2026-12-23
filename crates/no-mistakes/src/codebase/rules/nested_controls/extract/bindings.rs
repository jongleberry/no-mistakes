//! Which names a subtree declares or writes, and which of them holds `children`.

use crate::fx::{FxHashMap, FxHashSet};
use oxc_ast::ast::{
    AssignmentTarget, BindingIdentifier, BindingPattern, Expression, FormalParameters,
    FunctionBody, Program, SimpleAssignmentTarget, Statement,
};
use oxc_ast_visit::Visit;

#[derive(Clone, Copy)]
pub(super) enum Body<'s, 'a> {
    Block(&'s FunctionBody<'a>),
    Expression(&'s Expression<'a>),
    Missing,
}

#[derive(Default)]
pub(super) struct Names {
    declared: FxHashMap<String, usize>,
    written: FxHashSet<String>,
}

impl Names {
    pub(super) fn of(program: &Program<'_>) -> Self {
        let mut names = Self::default();
        names.visit_program(program);
        names
    }

    /// Declared once and never assigned, so a reference means that declaration.
    pub(super) fn stable(&self, name: &str) -> bool {
        self.declared.get(name) == Some(&1) && !self.written.contains(name)
    }
}

impl<'a> Visit<'a> for Names {
    fn visit_binding_identifier(&mut self, id: &BindingIdentifier<'a>) {
        *self.declared.entry(id.name.to_string()).or_default() += 1;
    }

    fn visit_assignment_target(&mut self, target: &AssignmentTarget<'a>) {
        if let Some(SimpleAssignmentTarget::AssignmentTargetIdentifier(id)) =
            target.as_simple_assignment_target()
        {
            self.written.insert(id.name.to_string());
        }
        oxc_ast_visit::walk::walk_assignment_target(self, target);
    }
}

/// The bindings through which one component reads its `children`.
#[derive(Default)]
pub(super) struct OwnChildren {
    children: Option<String>,
    props: Option<String>,
    /// Objects that still carry `children` when spread onto an element.
    carriers: FxHashSet<String>,
}

impl OwnChildren {
    pub(super) fn of(params: &FormalParameters<'_>, body: Body<'_, '_>) -> Self {
        let mut names = Names::default();
        names.visit_formal_parameters(params);
        match body {
            Body::Block(block) => names.visit_function_body(block),
            Body::Expression(expression) => names.visit_expression(expression),
            Body::Missing => {}
        }
        let mut own = Self::default();
        let Some(first) = params.items.first() else {
            return own;
        };
        match &first.pattern {
            BindingPattern::BindingIdentifier(id) if names.stable(&id.name) => {
                own.props = Some(id.name.to_string());
                own.carriers.insert(id.name.to_string());
                if let Body::Block(block) = body {
                    for statement in &block.statements {
                        own.destructured(statement, &names);
                    }
                }
            }
            pattern => own.pattern(pattern, &names),
        }
        own
    }

    /// `const { children, ...rest } = props;`
    fn destructured(&mut self, statement: &Statement<'_>, names: &Names) {
        let Statement::VariableDeclaration(declaration) = statement else {
            return;
        };
        for declarator in &declaration.declarations {
            if let Some(Expression::Identifier(init)) = &declarator.init {
                if self.props.as_deref() == Some(init.name.as_str()) {
                    self.pattern(&declarator.id, names);
                }
            }
        }
    }

    fn pattern(&mut self, pattern: &BindingPattern<'_>, names: &Names) {
        let BindingPattern::ObjectPattern(object) = pattern else {
            return;
        };
        let mut takes_children = false;
        for property in &object.properties {
            if crate::ast::property_key_name(&property.key).as_deref() != Some("children") {
                continue;
            }
            takes_children = true;
            if let BindingPattern::BindingIdentifier(id) = &property.value {
                if names.stable(&id.name) {
                    self.children = Some(id.name.to_string());
                }
            }
        }
        if let Some(rest) = &object.rest {
            if let BindingPattern::BindingIdentifier(id) = &rest.argument {
                if !takes_children && names.stable(&id.name) {
                    self.carriers.insert(id.name.to_string());
                }
            }
        }
    }

    pub(super) fn is_children(&self, expression: &Expression<'_>) -> bool {
        match expression {
            Expression::Identifier(id) => self.children.as_deref() == Some(id.name.as_str()),
            Expression::StaticMemberExpression(member) => {
                member.property.name == "children"
                    && matches!(&member.object, Expression::Identifier(object)
                        if self.props.as_deref() == Some(object.name.as_str()))
            }
            _ => false,
        }
    }

    pub(super) fn carries_children(&self, expression: &Expression<'_>) -> bool {
        matches!(expression, Expression::Identifier(id) if self.carriers.contains(id.name.as_str()))
    }
}
