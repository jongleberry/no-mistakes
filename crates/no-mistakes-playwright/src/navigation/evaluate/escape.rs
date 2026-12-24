use super::values::TestCall;
use super::{Arguments, Evaluator, Value, Values};

impl Evaluator<'_> {
    pub(super) fn escape_arguments(&mut self, arguments: &Arguments) {
        for values in arguments.given.iter().chain([&arguments.missing]) {
            self.escape(values);
        }
    }

    /// Unknown code received these values, so it can call everything in them.
    pub(super) fn escape(&mut self, values: &Values) {
        for value in values.iter() {
            let is_function = match value {
                Value::Function(..) => true,
                Value::Class(_)
                | Value::Instance(_)
                | Value::Object(_)
                | Value::Array(_)
                | Value::Module(_) => false,
                _ => continue,
            };
            if !self.escaped.insert(value) {
                continue;
            }
            let values = Values::one(value);
            if is_function {
                self.call_functions(&values, &Arguments::unknown());
                continue;
            }
            if matches!(value, Value::Class(_)) {
                let instance = self.construct(&values, &Arguments::unknown(), None);
                self.escape(&instance);
            }
            let members = self.members_of(&values);
            self.escape(&members);
        }
    }

    /// What an unknown function returns. One that receives a test object, such as
    /// `withCoverage(test)`, usually returns a test object with the same fixtures.
    pub(super) fn returned_by_unknown(arguments: &Arguments) -> Values {
        let mut values = Values::one(Value::Unknown);
        for argument in arguments.given.iter().flat_map(Values::iter) {
            if matches!(argument, Value::Test(TestCall::Run, Some(_))) {
                values.insert(argument);
            }
        }
        values
    }
}
