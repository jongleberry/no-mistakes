use super::{Effects, Frame, Modules, Object, Runtime};
use crate::fx::FxHashMap;
use crate::playwright::test_flow::{Statement, Value};
use std::rc::Rc;

impl<'a> Frame<'a> {
    pub(super) fn run(
        &mut self,
        statements: &[Statement],
        modules: &Modules<'a>,
        effects: &mut Effects,
    ) -> Option<Runtime<'a>> {
        for statement in statements {
            match statement {
                Statement::Bind(id, line, value) => {
                    let result =
                        self.value(value, self.call_line.or(Some(*line)), modules, effects)?;
                    self.bindings.insert(*id, result);
                }
                Statement::Call(line, value) => {
                    self.value(value, self.call_line.or(Some(*line)), modules, effects)?;
                }
                Statement::Return(line, value) => {
                    return self.value(value, self.call_line.or(Some(*line)), modules, effects);
                }
            }
        }
        Some(Runtime::Other)
    }

    pub(super) fn value(
        &self,
        value: &Value,
        line: Option<u32>,
        modules: &Modules<'a>,
        effects: &mut Effects,
    ) -> Option<Runtime<'a>> {
        Some(match value {
            Value::Binding(id) => self.bindings.get(id).cloned().unwrap_or(Runtime::Other),
            Value::Import(import)
                if import.specifier.as_ref() == "@playwright/test"
                    && import.name.as_ref() == "expect" =>
            {
                Runtime::Expect
            }
            Value::This => self.object.clone().map_or(Runtime::Other, Runtime::Object),
            Value::Trial => Runtime::Trial,
            Value::Member(owner, name) => match self.value(owner, line, modules, effects)? {
                Runtime::Object(object) => {
                    if let Some(page) = object.pages.get(name.as_str()) {
                        return Some(Runtime::Page(*page));
                    }
                    let field = object.class.fields.get(name)?;
                    let mut frame = self.in_object(Rc::clone(&object), line)?;
                    frame.bindings.clone_from(&object.params);
                    frame.value(field, line, modules, effects)?
                }
                assertion @ Runtime::Assertion(_) if name == "not" => assertion,
                _ => Runtime::Other,
            },
            Value::Call(callee, args, awaited) => {
                self.call(callee, args, *awaited, line, modules, effects)?
            }
            Value::New(import, args) => {
                let (file, class) = modules.class(self.file, import)?;
                let args = self.arguments(args, line, modules, effects)?;
                let pages = class
                    .pages
                    .iter()
                    .filter_map(|(name, index)| {
                        if let Some(Runtime::Page(page)) = args.get(*index) {
                            Some((name.as_str(), *page))
                        } else {
                            None
                        }
                    })
                    .collect::<FxHashMap<_, _>>();
                if pages.is_empty() {
                    return None;
                }
                effects.cross_file = true;
                let params = class
                    .params
                    .iter()
                    .filter_map(|(symbol, index)| Some((*symbol, args.get(*index)?.clone())))
                    .collect();
                Runtime::Object(Rc::new(Object {
                    file,
                    class,
                    pages,
                    params,
                }))
            }
            _ => Runtime::Other,
        })
    }

    pub(super) fn arguments(
        &self,
        args: &[Value],
        line: Option<u32>,
        modules: &Modules<'a>,
        effects: &mut Effects,
    ) -> Option<Vec<Runtime<'a>>> {
        args.iter()
            .map(|arg| self.value(arg, line, modules, effects))
            .collect()
    }

    pub(super) fn in_object(&self, object: Rc<Object<'a>>, line: Option<u32>) -> Option<Self> {
        (self.depth < 16).then(|| Self {
            file: object.file,
            bindings: FxHashMap::default(),
            object: Some(object),
            call_line: line,
            depth: self.depth + 1,
        })
    }
}
