use super::bindings::Binding;
use super::paths::static_string;
use super::visitor_file_paths::valid_segment;
use super::{ResourceCall, ResourceDiagnostic, ResourceDiagnosticKind, ResourceVisitor};
use oxc_ast::ast::{
    BindingPattern, CallExpression, Expression, FormalParameters, Statement,
    VariableDeclarationKind, VariableDeclarator,
};

#[derive(Default)]
pub(super) struct FileHelper {
    pub(super) reads: Vec<ResourceCall>,
    arguments: Vec<String>,
    unknown: bool,
    direct_callee: Option<u32>,
}

impl ResourceVisitor<'_> {
    // Only allocate helper state in files that could read through Node fs.
    // The actual call still has to resolve to a supported, unshadowed method.
    pub(super) fn note_file_module(&mut self, module: &str) {
        self.has_fs_import |= matches!(
            module,
            "fs" | "node:fs" | "fs/promises" | "node:fs/promises"
        );
    }

    // Keep calls and reads together by lexical binding, including calls that
    // precede the function declaration. Never substitute by spelling alone.
    pub(super) fn predeclare_file_helpers(&mut self, statements: &[Statement<'_>]) {
        if !self.has_fs_import && self.file_bases.is_empty() {
            return;
        }
        for statement in statements {
            match statement {
                Statement::FunctionDeclaration(function) => {
                    if let Some(id) = &function.id {
                        self.declare_file_helper(
                            id.name.as_str(),
                            function.span.start,
                            &function.params,
                        );
                    }
                }
                Statement::VariableDeclaration(decl)
                    if decl.kind == VariableDeclarationKind::Const =>
                {
                    for var in &decl.declarations {
                        self.bind_file_helper(var);
                    }
                }
                _ => {}
            }
        }
    }

    pub(super) fn bind_file_helper(&mut self, var: &VariableDeclarator<'_>) {
        let BindingPattern::BindingIdentifier(id) = &var.id else {
            return;
        };
        let (start, params) = match &var.init {
            Some(Expression::ArrowFunctionExpression(arrow)) => (arrow.span.start, &arrow.params),
            Some(Expression::FunctionExpression(function)) => {
                (function.span.start, &function.params)
            }
            _ => return,
        };
        self.declare_file_helper(id.name.as_str(), start, params);
    }

    fn declare_file_helper(&mut self, name: &str, start: u32, params: &FormalParameters<'_>) {
        if params.items.len() == 1 && params.rest.is_none() {
            self.file_helpers.entry(start).or_default();
            self.declare_binding(name, Some(Binding::FileHelper(start)));
        }
    }

    pub(super) fn bind_file_parameter(&mut self, params: &FormalParameters<'_>) {
        if self.file_helpers.is_empty() {
            return;
        }
        let [param] = params.items.as_slice() else {
            return;
        };
        let BindingPattern::BindingIdentifier(id) = &param.pattern else {
            return;
        };
        let Some(scope) = self.current_scope_id() else {
            return;
        };
        if self.file_helpers.contains_key(&scope.0) {
            self.declare_binding(id.name.as_str(), Some(Binding::FileParameter(scope.0)));
        }
    }

    pub(super) fn record_file_argument(&mut self, call: &CallExpression<'_>) {
        if self.file_helpers.is_empty() {
            return;
        }
        let Expression::Identifier(id) = &call.callee else {
            return;
        };
        let Some(Binding::FileHelper(index)) = self.binding(id.name.as_str()) else {
            return;
        };
        let helper = self.file_helpers.entry(index).or_default();
        // The AST walk visits this callee before any arguments. Exempt only
        // this identifier, including when the same helper is also an argument.
        helper.direct_callee = Some(id.span.start);
        match call.arguments.as_slice() {
            [arg] => match static_string(arg).filter(|value| valid_segment(value)) {
                Some(value) => helper.arguments.push(value),
                None => helper.unknown = true,
            },
            _ => helper.unknown = true,
        }
    }

    pub(super) fn record_reader_reference(&mut self, name: &str, offset: u32) {
        if self.file_helpers.is_empty() {
            return;
        }
        if let Some(Binding::FileHelper(index)) = self.binding(name) {
            let helper = self.file_helpers.entry(index).or_default();
            helper.unknown |= helper.direct_callee != Some(offset);
        }
    }

    pub(super) fn finish_file_helpers(&mut self) {
        for helper in self.file_helpers.values_mut() {
            helper.arguments.sort_unstable();
            helper.arguments.dedup();
            for read in &helper.reads {
                for argument in &helper.arguments {
                    let mut call = read.clone();
                    if call.path.base == super::ResourcePathBase::AnalysisRoot {
                        call.path.value.clone_from(argument);
                    } else {
                        call.path.value =
                            format!("{}/{}", read.path.value.trim_end_matches('/'), argument);
                    }
                    self.facts.calls.push(call);
                }
                if helper.unknown || helper.arguments.is_empty() {
                    self.facts.diagnostics.push(ResourceDiagnostic {
                        kind: ResourceDiagnosticKind::DynamicPath,
                        line: read.line,
                        function_scope: read.function_scope.clone(),
                        function_scope_id: read.function_scope_id,
                    });
                }
            }
        }
    }
}
