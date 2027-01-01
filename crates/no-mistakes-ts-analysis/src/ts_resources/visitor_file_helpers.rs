use super::bindings::Binding;
use super::paths::static_string;
use super::visitor_file_paths::valid_segment;
use super::{ResourceCall, ResourceVisitor};
use oxc_ast::ast::{
    Argument, BindingPattern, CallExpression, Declaration, Expression, FormalParameters, Statement,
    VariableDeclarationKind, VariableDeclarator,
};

pub(super) struct FileArguments {
    pub(super) values: Vec<Option<String>>,
    pub(super) scope: Option<String>,
    pub(super) id: Option<no_mistakes_ts_facts::extract::CallableId>,
}

#[derive(Default)]
pub(super) struct FileHelper {
    pub(super) reads: Vec<(usize, ResourceCall)>,
    pub(super) arguments: Vec<FileArguments>,
    pub(super) unknown: bool,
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
            let (declaration, exported) = match statement {
                Statement::ExportDeclaration(export) => (Some(&export.declaration), true),
                _ => (statement.as_declaration(), false),
            };
            match declaration {
                Some(Declaration::FunctionDeclaration(function)) => {
                    if let Some(id) = &function.id {
                        self.declare_file_helper(
                            id.name.as_str(),
                            function.span.start,
                            &function.params,
                            exported,
                        );
                    }
                }
                Some(Declaration::VariableDeclaration(decl))
                    if decl.kind == VariableDeclarationKind::Const =>
                {
                    for var in &decl.declarations {
                        self.bind_file_helper(var, exported);
                    }
                }
                _ => {}
            }
        }
    }

    pub(super) fn bind_file_helper(&mut self, var: &VariableDeclarator<'_>, exported: bool) {
        let BindingPattern::BindingIdentifier(id) = &var.id else {
            return;
        };
        let (start, params) = match &var.init {
            Some(Expression::StringLiteral(literal)) => {
                let index = self.file_literals.len();
                self.file_literals
                    .push(no_mistakes_ts_facts::ast::js_literal(literal).into_owned());
                self.declare_binding(id.name.as_str(), Some(Binding::FileLiteral(index)));
                return;
            }
            Some(Expression::ArrowFunctionExpression(arrow)) => (arrow.span.start, &arrow.params),
            Some(Expression::FunctionExpression(function)) => {
                (function.span.start, &function.params)
            }
            _ => return,
        };
        self.declare_file_helper(id.name.as_str(), start, params, exported);
    }

    fn declare_file_helper(
        &mut self,
        name: &str,
        start: u32,
        params: &FormalParameters<'_>,
        exported: bool,
    ) {
        if !params.items.is_empty() {
            // Local arguments are still useful when other files can call the export.
            self.file_helpers.entry(start).or_default().unknown |= exported;
            self.declare_binding(name, Some(Binding::FileHelper(start)));
        }
    }

    pub(super) fn bind_file_parameter(&mut self, params: &FormalParameters<'_>) {
        if self.file_helpers.is_empty() {
            return;
        }
        let Some(scope) = self.current_scope_id() else {
            return;
        };
        if self.file_helpers.contains_key(&scope.0) {
            for (position, param) in params.items.iter().enumerate() {
                if let BindingPattern::BindingIdentifier(id) = &param.pattern {
                    self.declare_binding(
                        id.name.as_str(),
                        Some(Binding::FileParameter(scope.0, position)),
                    );
                }
            }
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
        // A spread can shift every subsequent position.
        let values = call
            .arguments
            .iter()
            .take_while(|arg| !matches!(arg, Argument::SpreadElement(_)))
            .map(|arg| {
                let value = match arg {
                    Argument::Identifier(id) => {
                        let Binding::FileLiteral(index) = self.binding(id.name.as_str())? else {
                            return None;
                        };
                        self.file_literals[index].clone()
                    }
                    _ => static_string(arg)?,
                };
                valid_segment(&value).then_some(value)
            })
            .collect();
        let arguments = FileArguments {
            values,
            scope: self.current_scope(),
            id: self.current_scope_id(),
        };
        let helper = self.file_helpers.entry(index).or_default();
        helper.direct_callee = Some(id.span.start);
        helper.arguments.push(arguments);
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
}
