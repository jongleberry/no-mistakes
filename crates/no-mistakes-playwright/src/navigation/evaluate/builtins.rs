use super::values::TestCall;
use super::{Arguments, Cell, Evaluator, Site, Value, Values};

impl Evaluator<'_> {
    /// Methods of arrays, promises, test objects and Playwright objects the project
    /// did not write. `None` means that the call is not one of them.
    pub(super) fn call_built_in(
        &mut self,
        site: Site,
        objects: &Values,
        name: &str,
        arguments: &Arguments,
    ) -> Option<Values> {
        if objects
            .iter()
            .any(|object| matches!(object, Value::Array(_)))
        {
            return self.call_array(site, objects, name, arguments);
        }
        let is_function = |object| matches!(object, Value::Function(..));
        if !objects.is_empty() && objects.iter().all(is_function) {
            return self.call_function_method(objects, name, arguments);
        }
        match name {
            "then" if objects.is_known() => {
                let resolved = Arguments {
                    given: vec![objects.clone()],
                    missing: Values::one(Value::Unknown),
                };
                Some(self.call_functions(&arguments.get(0), &resolved))
            }
            // `test` from a package the analysis cannot read.
            "extend" => {
                let parent = Values::one(Value::Unknown);
                self.add(Cell::Parents(site), &parent);
                Some(Values::one(Value::Test(TestCall::Run, Some(site))))
            }
            "skip" | "fixme" | "afterEach" | "afterAll" => Some(Values::one(Value::Unknown)),
            _ => self.playwright_call(site, objects, name, arguments),
        }
    }

    /// `open.bind(page)` and `open.call(page, ...)`. The receiver a method came
    /// from stays, because the arguments seldom name another one.
    fn call_function_method(
        &mut self,
        functions: &Values,
        name: &str,
        arguments: &Arguments,
    ) -> Option<Values> {
        match (name, arguments.given.len()) {
            ("bind", 0 | 1) => Some(functions.clone()),
            ("call", 1..) => {
                let passed = Arguments {
                    given: arguments.given[1..].to_vec(),
                    missing: arguments.missing.clone(),
                };
                Some(self.call_functions(functions, &passed))
            }
            _ => None,
        }
    }

    fn call_array(
        &mut self,
        site: Site,
        arrays: &Values,
        name: &str,
        arguments: &Arguments,
    ) -> Option<Values> {
        let callback = arguments.get(0);
        let items = self.items(arrays);
        let passed = Arguments {
            given: vec![items.clone()],
            missing: Values::one(Value::Unknown),
        };
        match name {
            "forEach" | "some" | "every" => {
                self.call_functions(&callback, &passed);
                Some(Values::one(Value::Undefined))
            }
            "map" | "flatMap" => {
                let mapped = self.call_functions(&callback, &passed);
                Some(self.new_array(site, &mapped))
            }
            "filter" | "slice" | "sort" | "reverse" => {
                self.call_functions(&callback, &passed);
                Some(self.new_array(site, &items))
            }
            "push" | "unshift" => {
                for array in arrays.iter() {
                    if let Value::Array(array) = array {
                        self.add(Cell::Items(array), &arguments.from(0));
                    }
                }
                Some(Values::one(Value::Unknown))
            }
            "find" | "at" => {
                self.call_functions(&callback, &passed);
                Some(items)
            }
            _ => None,
        }
    }
}
