use super::super::{bindings::Runner, retry_count, Collector};
use super::combinations::Configs;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::Expression;
use oxc_semantic::SymbolId;

/// One value that a parameter or a member such as `suite.retries` can have.
#[derive(Clone, Copy)]
pub(super) enum Held<'ast> {
    Value(&'ast Expression<'ast>),
    /// `undefined`, which leaves the runner's default of no retries.
    Nothing,
    Unread,
}

impl<'ast> Collector<'_, 'ast> {
    /// The highest retry count that `value` can have.
    pub(super) fn count(&self, value: &'ast Expression<'ast>, runner: Runner) -> Option<u64> {
        self.highest(value, runner, &mut Vec::new())
    }

    fn highest(
        &self,
        value: &'ast Expression<'ast>,
        runner: Runner,
        seen: &mut Vec<SymbolId>,
    ) -> Option<u64> {
        let held = match unwrap_ts_wrappers(self.resolve_const(value)) {
            Expression::ConditionalExpression(choice) => vec![
                Held::Value(&choice.consequent),
                Held::Value(&choice.alternate),
            ],
            Expression::Identifier(name) => {
                let symbol = self.bindings.symbol(name)?;
                // Functions can pass a parameter to each other in a circle.
                if seen.contains(&symbol) {
                    return Some(0);
                }
                seen.push(symbol);
                self.read_constants.held(symbol)?
            }
            Expression::StaticMemberExpression(member) if self.read_constants.step() => {
                let configs = self.configs(&member.object, runner);
                held(&configs, member.property.name.as_str())
            }
            value => return retry_count(value),
        };
        held.into_iter().try_fold(0, |highest, held| match held {
            Held::Value(value) => Some(self.highest(value, runner, seen)?.max(highest)),
            Held::Nothing => Some(highest),
            Held::Unread => None,
        })
    }
}

/// Every value that `configs` have under `name`.
pub(super) fn held<'ast>(configs: &Configs<'ast>, name: &str) -> Vec<Held<'ast>> {
    let mut found = Vec::new();
    for config in &configs.0 {
        let settings = config.settings(name);
        if !config.unread(name).is_empty() {
            found.push(Held::Unread);
        } else if !settings.iter().any(|setting| setting.certain) {
            found.push(Held::Nothing);
        }
        let values = settings.into_iter().map(|setting| setting.property.value);
        found.extend(values.map(|value| value.map_or(Held::Unread, Held::Value)));
    }
    found
}
