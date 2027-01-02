use super::values::TestCall;
use super::{Arguments, Cell, Evaluator, FileId, Receiver, Site, Value, Values};
use crate::navigation::ir::{entries, Expr, ExprId, List};

impl Evaluator<'_> {
    pub(super) fn arguments(&mut self, file: FileId, arguments: List) -> Arguments {
        let facts = self.facts_arc(file);
        let arguments = facts.list(arguments);
        let mut given = Vec::with_capacity(arguments.len());
        let mut missing = Values::one(Value::Undefined);
        for argument in arguments {
            if let Expr::Spread(items) = self.expression(file, *argument) {
                // Each later position can hold any of the values from here on.
                let items = self.eval(file, items);
                missing = missing.defined();
                missing.insert(Value::Unknown);
                missing.extend(&self.items(&items));
            } else if missing.contains(Value::Unknown) {
                missing.extend(&self.eval(file, *argument));
            } else {
                given.push(self.eval(file, *argument));
            }
        }
        Arguments { given, missing }
    }

    /// Run a function body with these arguments and return what it returns.
    pub(super) fn invoke(
        &mut self,
        function: Site,
        receiver: Receiver,
        arguments: &Arguments,
    ) -> Values {
        let (file, id) = function;
        if self.at_limit() {
            return Values::default();
        }
        self.reach(file, id);
        let this = match receiver {
            Receiver::None => None,
            Receiver::Class(class) => Some(Value::Class(class)),
            Receiver::Instance(instance) => Some(Value::Instance(instance)),
            Receiver::Object(object) => Some(Value::Object(object)),
        };
        // A module variable that this function writes reads the original file.
        let origin = self.files[file as usize].origin;
        let facts = self.facts_arc(file);
        for file in std::iter::once(file).chain((origin != file).then_some(origin)) {
            if let Some(this) = this {
                self.add(Cell::This((file, id)), &Values::one(this));
            }
            let (parameters, rest) = facts.functions[id as usize];
            for index in 0..parameters {
                let values = arguments.get(index as usize);
                self.add(Cell::Parameter((file, id), index), &values);
            }
            if let Some(rest) = rest {
                let values = arguments.from(parameters as usize);
                self.add(Cell::Items((file, rest)), &values);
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

    pub(super) fn call(&mut self, site: Site, callee: ExprId, inputs: List) -> Values {
        let file = site.0;
        let callee_expression = self.expression(file, callee);
        let arguments = self.arguments(file, inputs);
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
                    let parents = arguments.from(0);
                    self.has_base_override |= parents
                        .iter()
                        .any(|value| !matches!(value, Value::Test(..)));
                    self.add(Cell::Parents(site), &parents);
                    values.insert(Value::Test(TestCall::Run, Some(site)));
                }
                Value::Use(test, name) => {
                    self.add(Cell::Fixture(test, name), &arguments.get(0));
                    values.insert(Value::Undefined);
                }
                Value::Undefined | Value::Falsy | Value::Unknown => {}
                _ => open = true,
            }
        }
        let goto_receiver = match callee_expression {
            Expr::Member(receiver, name) if self.facts(file).text(name) == "goto" => Some(receiver),
            _ => None,
        };
        let helper = self
            .navigation_helper(site)
            .map(|helper| helper.destination);
        if let Some(receiver) = goto_receiver {
            // `goto()` and `goto(undefined)` are not navigations. A URL that only
            // turns out to be `undefined` can be one that other code sets.
            let url = self.list(file, inputs).first().copied();
            let given =
                url.is_some_and(|url| !matches!(self.expression(file, url), Expr::Undefined));
            let receiver = self.eval(file, receiver);
            let project_page = super::navigations::uses_project_page(&receiver);
            if let Some(destination) =
                helper.filter(|_| !receiver.iter().any(super::playwright::is_page))
            {
                self.record_helper(site, inputs, &arguments, destination);
            } else {
                self.record_navigation(site, open && given, project_page, &arguments);
            }
        } else if let Some(destination) = helper {
            self.record_helper(site, inputs, &arguments, destination);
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
        self.has_base_override |= self.opaque_test(file, callee, arguments);
        let facts = self.facts_arc(file);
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
        Self::returned_by_unknown(arguments)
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
}
