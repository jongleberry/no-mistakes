use super::values::TestCall;
use super::{Arguments, Cell, Evaluator, Site, TextId, Value, Values};
use crate::navigation::ir::Key;

impl Evaluator<'_> {
    pub(super) fn call_test(
        &mut self,
        site: Site,
        kind: TestCall,
        test: Option<Site>,
        arguments: &Arguments,
    ) -> Values {
        match kind {
            TestCall::Skip => Values::one(Value::Undefined),
            TestCall::Extend => {
                let parent = Values::one(Value::Test(TestCall::Run, test));
                self.add(Cell::Parents(site), &parent);
                Values::one(Value::Test(TestCall::Run, Some(site)))
            }
            TestCall::UseOptions => {
                self.set_options(&arguments.get(0));
                Values::one(Value::Undefined)
            }
            TestCall::Run => {
                let fixtures = Arguments {
                    given: vec![Values::one(Value::Fixtures(test, None))],
                    missing: Value::Unknown,
                };
                let mut values = Values::default();
                for callback in &arguments.given {
                    values.extend(&self.call_functions(callback, &fixtures));
                }
                if let Some(test) = test {
                    self.run_automatic_fixtures(test);
                }
                values
            }
        }
    }

    fn set_options(&mut self, options: &Values) {
        for option in options.iter() {
            let Value::Object(object) = option else {
                continue;
            };
            for &(key, value) in self.properties(object) {
                if let Key::Named(name) = key {
                    let name = self.text_id(object.0, name);
                    let values = self.eval(object.0, value);
                    self.add(Cell::Option(name), &values);
                }
            }
        }
    }

    pub(super) fn test_member(&self, call: TestCall, test: Option<Site>, name: TextId) -> Value {
        match (call, &*self.texts[name as usize]) {
            (TestCall::Skip, _) => Value::Test(TestCall::Skip, test),
            (TestCall::Run, "skip" | "fixme" | "afterEach" | "afterAll") => {
                Value::Test(TestCall::Skip, test)
            }
            (TestCall::Run, "extend") => Value::Test(TestCall::Extend, test),
            (TestCall::Run, "use") => Value::Test(TestCall::UseOptions, test),
            (
                TestCall::Run,
                "only" | "describe" | "step" | "beforeEach" | "beforeAll" | "serial" | "parallel"
                | "fail" | "slow",
            ) => Value::Test(TestCall::Run, test),
            _ => Value::Unknown,
        }
    }
}
