use super::{BTreeMap, Evidence, MountWrites};
use oxc_ast::ast::{Expression, Statement};

pub(super) struct Frame<'a> {
    bindings: BTreeMap<String, &'a Expression<'a>>,
    written: MountWrites,
    functions: super::factories::Functions<'a>,
    previous: BTreeMap<String, Option<Option<u32>>>,
}

impl<'a> Evidence<'_, 'a> {
    pub(super) fn visible_bindings(&self) -> &BTreeMap<String, &'a Expression<'a>> {
        self.scopes
            .last()
            .map_or(self.bindings, |frame| &frame.bindings)
    }

    /// Resolve declarations once per block, restoring shadowed locals on exit.
    pub(super) fn enter_block(&mut self, statements: &'a [Statement<'a>]) {
        let (mut bindings, mut written) = match self.scopes.last() {
            Some(parent) => (parent.bindings.clone(), parent.written.clone()),
            None => (self.bindings.clone(), self.written.clone()),
        };
        let mut functions = self
            .scopes
            .last()
            .map_or(&self.functions, |parent| &parent.functions)
            .clone();
        super::factories::collect(statements, &mut functions);
        let mut previous = BTreeMap::new();
        for statement in statements {
            if let Statement::VariableDeclaration(vars) = statement {
                if vars.kind == oxc_ast::ast::VariableDeclarationKind::Var {
                    continue;
                }
                for var in &vars.declarations {
                    for id in var.id.get_binding_identifiers() {
                        let name = id.name.as_str();
                        bindings.remove(name);
                        previous.insert(name.to_owned(), self.locals.remove(name));
                    }
                }
            }
        }
        super::super::patterns::collect(statements, &mut bindings);
        written.unknown_patterns(statements, &bindings);
        self.scopes.push(Frame {
            bindings,
            written,
            previous,
            functions,
        });
    }

    pub(super) fn function_vars(&mut self, vars: &'a oxc_ast::ast::VariableDeclaration<'a>) {
        if self.scopes.is_empty() || vars.kind != oxc_ast::ast::VariableDeclarationKind::Var {
            return;
        }
        let mut hoisted = BTreeMap::new();
        for var in &vars.declarations {
            if let Some(value) = &var.init {
                super::super::patterns::bind(&var.id, value, &mut hoisted);
            }
            for id in var.id.get_binding_identifiers() {
                if let Some(value) = hoisted.get(id.name.as_str()) {
                    self.replacements.push((id.name.as_str(), *value));
                }
            }
        }
    }

    pub(super) fn exit_block(&mut self) {
        if let Some(frame) = self.scopes.pop() {
            for (name, previous) in frame.previous {
                self.locals.remove(&name);
                if let Some(value) = previous {
                    self.locals.insert(name, value);
                }
            }
        }
    }

    pub(super) fn scoped_result(&self, value: &Expression<'a>) -> Option<u32> {
        self.scoped_selection(value, &[])
    }

    pub(super) fn scoped_selection(
        &self,
        value: &Expression<'a>,
        keys: &[Option<String>],
    ) -> Option<u32> {
        let result = |context: &Evidence<'_, 'a>| {
            if keys.is_empty() {
                context.returned_value(value)
            } else {
                context.at(value, keys)
            }
        };
        let Some(frame) = self.scopes.last() else {
            return result(self);
        };
        let mut child = Evidence::new(self.program, &frame.bindings, &frame.written);
        child.functions.clone_from(&frame.functions);
        child.active.clone_from(&self.active);
        child.changes.clone_from(&self.changes);
        child.replacements.clone_from(&self.replacements);
        child.locals.clone_from(&self.locals);
        result(&child)
    }
}
