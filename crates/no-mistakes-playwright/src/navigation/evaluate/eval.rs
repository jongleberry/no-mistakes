use super::values::{Cell, FileId, Receiver, Value, Values};
use super::{Evaluator, Memo, ReachedFunction};
use crate::navigation::ir::{entries, Expr, ExprId, FunctionId};

impl Evaluator<'_> {
    pub(super) fn at_limit(&self) -> bool {
        self.reached.len() >= super::FUNCTION_LIMIT
    }

    pub(super) fn settle(&mut self) {
        loop {
            self.propagate_changes();
            self.changes.push(0);
            self.changed_since.push(0);
            let round = self.changes.len() - 1;
            self.escaped.clear();
            let mut next = 0;
            while next < self.reached.len() {
                if self.at_limit() {
                    return;
                }
                let entry = self.reached[next];
                let (file, function) = entry.site;
                if entry.last_round != 0 && !self.dependencies_changed(entry.last_round, entry.read)
                {
                    next += 1;
                    continue;
                }
                let outer = std::mem::take(&mut self.read);
                let facts = self.facts_arc(file);
                for effect in entries(&facts.effects, function) {
                    self.eval_effect(file, effect);
                }
                let read = std::mem::replace(&mut self.read, outer);
                self.read |= read;
                self.reached[next].last_round = round;
                self.reached[next].read = read;
                next += 1;
            }
            if self.changes.last() == Some(&0) {
                return;
            }
        }
    }

    pub(super) fn reach(&mut self, file: FileId, function: FunctionId) {
        if !self.at_limit() && self.reached_set.insert((file, function)) {
            self.reached.push(ReachedFunction {
                site: (file, function),
                last_round: 0,
                read: 0,
            });
        }
    }

    pub(super) fn eval(&mut self, file: FileId, id: ExprId) -> Values {
        match self.expression(file, id) {
            Expr::Unknown | Expr::Global(_) => Values::one(Value::Unknown),
            Expr::Undefined => Values::one(Value::Undefined),
            Expr::Text(text) => Values::one(Value::Text(self.text_id(file, text))),
            Expr::Parameter(function, index) => self.cell(Cell::Parameter((file, function), index)),
            Expr::This(function) => self.cell(Cell::This((file, function))),
            Expr::Object(_) => Values::one(Value::Object((file, id))),
            Expr::Array(_) | Expr::Rest => Values::one(Value::Array((file, id))),
            Expr::Function(function) => {
                Values::one(Value::Function((file, function), Receiver::None))
            }
            expression => self.memoized(Memo::Expression((file, id)), |evaluator| {
                evaluator.compute(file, id, expression)
            }),
        }
    }

    pub(super) fn eval_effect(&mut self, file: FileId, id: ExprId) {
        match self.expression(file, id) {
            Expr::Unknown
            | Expr::Global(_)
            | Expr::Undefined
            | Expr::Text(_)
            | Expr::Parameter(..)
            | Expr::This(_)
            | Expr::Object(_)
            | Expr::Array(_)
            | Expr::Rest
            | Expr::Function(_) => {}
            expression => self.memoized_discard(Memo::Expression((file, id)), |evaluator| {
                evaluator.compute(file, id, expression)
            }),
        }
    }
}
