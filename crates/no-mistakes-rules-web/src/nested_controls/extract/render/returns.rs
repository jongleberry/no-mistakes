//! Follow only statements that can affect the component or map callback's output.

use super::super::bindings::Body;
use super::{Collector, Render};
use oxc_ast::ast::{FunctionBody, Statement};
use oxc_semantic::SymbolId;
use Render::{Many, Unknown};

impl Collector<'_, '_, '_> {
    pub(in super::super) fn output(&self, body: Body<'_, '_>) -> Render {
        match body {
            Body::Expression(expr) => self.render(expr, None),
            Body::Block(block) => self.returns(block, None),
            Body::Missing => Unknown,
        }
    }

    pub(in super::super) fn returns(
        &self,
        block: &FunctionBody<'_>,
        item: Option<SymbolId>,
    ) -> Render {
        let mut values = Vec::new();
        for stmt in &block.statements {
            if self.collect_returns(stmt, item, &mut values) {
                break;
            }
        }
        if values.len() == 1 {
            values.remove(0)
        } else {
            Many(values)
        }
    }

    /// Collect possible outputs and stop a sequence only when no path falls through.
    fn collect_returns(
        &self,
        stmt: &Statement<'_>,
        item: Option<SymbolId>,
        values: &mut Vec<Render>,
    ) -> bool {
        match stmt {
            Statement::VariableDeclaration(_) | Statement::ExpressionStatement(_) => false,
            Statement::ReturnStatement(ret) => {
                if let Some(expr) = &ret.argument {
                    values.push(self.render(expr, item));
                }
                true
            }
            Statement::BlockStatement(block) => block
                .body
                .iter()
                .any(|s| self.collect_returns(s, item, values)),
            Statement::IfStatement(branch) => {
                let consequent = self.collect_returns(&branch.consequent, item, values);
                let alternate = branch
                    .alternate
                    .as_ref()
                    .is_some_and(|s| self.collect_returns(s, item, values));
                consequent && alternate
            }
            _ => {
                values.push(Unknown);
                false
            }
        }
    }
}
