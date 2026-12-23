use super::values::TestCall;
use super::{Arguments, Cell, Evaluator, FileId, Receiver, Site, Value, Values};
use crate::navigation::ir::{entries, Expr, ExprId, List};

impl Evaluator<'_> {
    pub(super) fn arguments(&mut self, file: FileId, arguments: List) -> Arguments {
        let arguments = self.list(file, arguments);
        let mut given = Vec::with_capacity(arguments.len());
        for argument in arguments {
            if let Expr::Spread(items) = self.expression(file, *argument) {
                // Positions after a spread are not known.
                let items = self.eval(file, items);
                let items = self.items(&items);
                self.escape(&items);
                return Arguments {
                    given,
                    missing: Value::Unknown,
                };
            }
            given.push(self.eval(file, *argument));
        }
        Arguments {
            given,
            missing: Value::Undefined,
        }
    }

    /// Run a function body with these arguments and return what it returns.
    pub(super) fn invoke(
        &mut self,
        function: Site,
        receiver: Receiver,
        arguments: &Arguments,
    ) -> Values {
        let (file, id) = function;
        self.reach(file, id);
        let facts = self.facts(file);
        let this = match receiver {
            Receiver::None => None,
            Receiver::Class(class) => Some(Value::Class(class)),
            Receiver::Instance(instance) => Some(Value::Instance(instance)),
            Receiver::Object(object) => Some(Value::Object(object)),
        };
        // A module variable that this function writes reads the original file.
        let origin = self.files[file as usize].origin;
        for file in std::iter::once(file).chain((origin != file).then_some(origin)) {
            if let Some(this) = this {
                self.add(Cell::This((file, id)), &Values::one(this));
            }
            for index in 0..facts.functions[id as usize] {
                let values = arguments.get(index as usize);
                self.add(Cell::Parameter((file, id), index), &values);
            }
        }
        let mut values = Values::default();
        let returns = entries(&facts.returns, id);
        if returns.len() == 0 {
            values.insert(Value::Undefined);
        }
        for returned in returns {
            values.extend(&self.eval(file, returned));
        }
        values
    }

    pub(super) fn call(&mut self, site: Site, callee: ExprId, arguments: List) -> Values {
        let file = site.0;
        let callee_expression = self.expression(file, callee);
        let arguments = self.arguments(file, arguments);
        if let Expr::Super(class, this) = callee_expression {
            self.call_super((file, class), (file, this), &arguments);
            return Values::one(Value::Undefined);
        }
        let callees = self.eval(file, callee);
        let mut values = Values::default();
        let mut open = self.is_open(&callees);
        for callee in callees.iter() {
            match callee {
                Value::Function(function, receiver) => {
                    values.extend(&self.invoke(function, receiver, &arguments));
                }
                Value::Test(kind, test) => {
                    values.extend(&self.call_test(site, kind, test, &arguments));
                }
                Value::MergeTests => {
                    for tests in &arguments.given {
                        self.add(Cell::Parents(site), tests);
                    }
                    values.insert(Value::Test(TestCall::Run, Some(site)));
                }
                Value::Use(test, name) => {
                    self.add(Cell::Fixture(test, name), &arguments.get(0));
                    values.insert(Value::Undefined);
                }
                Value::Undefined => {}
                Value::Unknown => {}
                _ => open = true,
            }
        }
        if matches!(callee_expression, Expr::Member(_, name) if self.facts(file).text(name) == "goto")
        {
            self.record_navigation(site, open, &arguments);
        }
        if open {
            values.extend(&self.call_unknown(site, callee_expression, &arguments));
        }
        values
    }

    /// A call that does not lead to project code. A few built-in functions pass
    /// values on. Any other one can call whatever it is given.
    fn call_unknown(&mut self, site: Site, callee: Expr, arguments: &Arguments) -> Values {
        let file = site.0;
        let facts = self.facts(file);
        match callee {
            Expr::Global(name) if matches!(facts.text(name), "require" | "import") => {
                return self.require(file, &arguments.get(0));
            }
            Expr::Member(object, name) => {
                if let Expr::Global(global) = self.expression(file, object) {
                    match (facts.text(global), facts.text(name)) {
                        ("Promise", "all" | "resolve") | ("Object", "freeze") => {
                            return arguments.get(0);
                        }
                        ("Object", "values") => {
                            let items = self.members_of(&arguments.get(0));
                            return self.new_array(site, &items);
                        }
                        _ => {}
                    }
                }
                let objects = self.eval(file, object);
                let built_in = self.call_built_in(site, &objects, facts.text(name), arguments);
                if let Some(values) = built_in {
                    return values;
                }
                let name = self.text_id(file, name);
                for object in objects.iter() {
                    let object = Values::one(object);
                    // `bind`, `call` and `apply`, or a method of an unknown base class.
                    let member = self.member(&object, name);
                    if self.is_open(&member) {
                        self.escape(&object);
                    }
                }
            }
            _ => {}
        }
        self.escape_arguments(arguments);
        Values::one(Value::Unknown)
    }

    pub(super) fn call_functions(&mut self, functions: &Values, arguments: &Arguments) -> Values {
        let mut values = Values::default();
        for function in functions.iter() {
            if let Value::Function(function, receiver) = function {
                values.extend(&self.invoke(function, receiver, arguments));
            }
        }
        values
    }

    pub(super) fn escape_arguments(&mut self, arguments: &Arguments) {
        for values in &arguments.given {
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
}
