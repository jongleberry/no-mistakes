//! OXC owns descent. Fact builders only describe a node, never visit its children.
use super::super::facts::{ExprFact, FileFacts, FnId, LazyTest, SymId, Target};
use super::guards::Place;
use no_mistakes_core::fx::{FxHashMap, FxHashSet};
use oxc_ast::{
    ast::{
        ArrowFunctionExpression, AssignmentExpression, BindingPattern, CallExpression,
        ConditionalExpression, ExportDefaultDeclaration, Function, FunctionBody, FunctionType,
        IfStatement, LogicalExpression, NewExpression, ObjectExpression, ReturnStatement,
        TaggedTemplateExpression, VariableDeclaration, VariableDeclarationKind,
    },
    AstKind,
};
use oxc_ast_visit::{walk, Visit};
use oxc_semantic::Scoping;
use oxc_syntax::scope::ScopeFlags;

#[derive(Default)]
pub(super) struct Frame {
    pub(super) id: FnId,
    pub(super) exits: usize,
    pub(super) conditional: usize,
    pub(super) guard: Option<(Place, LazyTest)>,
    pub(super) sink: Option<String>,
}

impl Frame {
    pub(super) fn is_conditional(&self) -> bool {
        self.conditional > 0
    }
}

pub(super) struct ExtractCtx<'a, 'b> {
    pub(super) receivers: FxHashMap<SymId, super::headers::Receiver>,
    pub(super) functions: FxHashMap<u32, FnId>,
    pub(super) header_objects: FxHashSet<u32>,
    pub(super) frame: Frame,
    pub(super) facts: &'a mut FileFacts,
    pub(super) scoping: &'a Scoping,
    pub(super) local_aliases: &'b mut FxHashMap<SymId, Target>,
}

fn conditional(node: AstKind<'_>) -> bool {
    matches!(
        node,
        AstKind::ChainExpression(_)
            | AstKind::SwitchCase(_)
            | AstKind::CatchClause(_)
            | AstKind::ForStatement(_)
            | AstKind::ForOfStatement(_)
            | AstKind::ForInStatement(_)
            | AstKind::WhileStatement(_)
            | AstKind::DoWhileStatement(_)
    )
}

impl<'a> Visit<'a> for ExtractCtx<'_, '_> {
    fn enter_node(&mut self, kind: AstKind<'a>) {
        self.frame.conditional += usize::from(conditional(kind));
        self.frame.exits += usize::from(matches!(
            kind,
            AstKind::ReturnStatement(_) | AstKind::ThrowStatement(_)
        ));
    }
    fn leave_node(&mut self, kind: AstKind<'a>) {
        self.frame.conditional -= usize::from(conditional(kind));
    }

    fn visit_function(&mut self, func: &Function<'a>, flags: ScopeFlags) {
        if func.body.is_none() {
            return;
        }
        let parent = self.frame.id;
        let child = self.extract_fn_expr(parent, func, None);
        if func.r#type == FunctionType::FunctionDeclaration {
            self.register_decl(parent, child, func);
        }
        let outer = self.enter_function(child, &func.params);
        walk::walk_function(self, func, flags);
        self.frame = outer;
    }

    fn visit_arrow_function_expression(&mut self, arrow: &ArrowFunctionExpression<'a>) {
        let child = self.extract_arrow(self.frame.id, arrow, None);
        let outer = self.enter_function(child, &arrow.params);
        if let Some(expr) = arrow.body.as_expression() {
            self.record_return(Some(expr));
        }
        walk::walk_arrow_function_expression(self, arrow);
        self.frame = outer;
    }

    fn visit_function_body(&mut self, body: &FunctionBody<'a>) {
        walk::walk_function_body(self, body);
        let returns = &mut self.facts.functions[self.frame.id].returns;
        if !returns.is_empty()
            && !body
                .statements
                .iter()
                .any(no_mistakes_ts_facts::syntax_helpers::statement_always_exits)
        {
            returns.push(ExprFact::Unknown);
        }
    }

    fn visit_return_statement(&mut self, ret: &ReturnStatement<'a>) {
        self.record_return(ret.argument.as_ref());
        walk::walk_return_statement(self, ret);
    }

    fn visit_export_default_declaration(&mut self, export: &ExportDefaultDeclaration<'a>) {
        self.extract_export_default(self.frame.id, export);
        walk::walk_export_default_declaration(self, export);
    }

    fn visit_variable_declaration(&mut self, var: &VariableDeclaration<'a>) {
        for decl in &var.declarations {
            self.extract_declarator(
                self.frame.id,
                var.kind == VariableDeclarationKind::Const,
                decl,
            );
            let previous = self.frame.sink.take();
            if let BindingPattern::BindingIdentifier(id) = &decl.id {
                self.frame.sink = Some(id.name.to_string());
            }
            self.visit_variable_declarator(decl);
            self.frame.sink = previous;
        }
    }

    fn visit_if_statement(&mut self, branch: &IfStatement<'a>) {
        self.visit_expression(&branch.test);
        self.visit_branches(branch);
    }

    fn visit_logical_expression(&mut self, expr: &LogicalExpression<'a>) {
        self.visit_expression(&expr.left);
        self.frame.conditional += 1;
        self.visit_expression(&expr.right);
        self.frame.conditional -= 1;
    }

    fn visit_conditional_expression(&mut self, expr: &ConditionalExpression<'a>) {
        self.visit_expression(&expr.test);
        self.frame.conditional += 1;
        self.visit_expression(&expr.consequent);
        self.visit_expression(&expr.alternate);
        self.frame.conditional -= 1;
    }

    fn visit_assignment_expression(&mut self, assign: &AssignmentExpression<'a>) {
        self.record_assignment(assign);
        walk::walk_assignment_expression(self, assign);
    }

    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        let sink = self.record_call(self.frame.id, call);
        let previous = std::mem::replace(&mut self.frame.sink, sink);
        walk::walk_call_expression(self, call);
        self.frame.sink = previous;
    }

    fn visit_tagged_template_expression(&mut self, tagged: &TaggedTemplateExpression<'a>) {
        self.record_tagged_template(self.frame.id, tagged);
        walk::walk_tagged_template_expression(self, tagged);
    }

    fn visit_new_expression(&mut self, new: &NewExpression<'a>) {
        let headers = self.is_headers_constructor(&new.callee);
        let previous = self.frame.sink.take();
        if headers {
            self.frame.sink = Some("Headers".into());
            self.scan_new_headers(self.frame.id, &new.arguments, new.span.start as usize);
        }
        walk::walk_new_expression(self, new);
        self.frame.sink = previous;
    }

    fn visit_object_expression(&mut self, obj: &ObjectExpression<'a>) {
        let headers = self.header_objects.remove(&obj.span.start);
        self.scan_object_keys(self.frame.id, obj, headers);
        walk::walk_object_expression(self, obj);
    }
}
