use super::Field;
use no_mistakes_core::codebase::ts_source::facts::cross_module::jsx::{
    Attribute, FileFacts, Shape, Site,
};
use no_mistakes_core::diagnostics::InvocationObserver;
use no_mistakes_core::fx::{fx_map, FxHashMap};
use oxc_semantic::SymbolId;

pub(in crate::cross_module::components) fn site_input(
    file: &FileFacts,
    site: &Site,
    name: &str,
    observer: Option<&InvocationObserver>,
) -> Field {
    site.attrs
        .iter()
        .fold(Field::Absent, |field, attr| match attr {
            Attribute::Key(key) if key == name => Field::Replaced,
            Attribute::Spread { offset, shape } => Shapes::new(
                file,
                name,
                None,
                file.forwarding_spreads.get(offset).copied(),
                observer,
            )
            .evaluate(shape)
            .over(field, true),
            _ => field,
        })
}

pub(super) struct Shapes<'a> {
    file: &'a FileFacts,
    name: &'a str,
    parameter: Option<SymbolId>,
    excluded: Option<SymbolId>,
    observer: Option<&'a InvocationObserver>,
    bindings: FxHashMap<SymbolId, Option<Field>>,
    cycle: bool,
}

impl<'a> Shapes<'a> {
    pub(super) fn new(
        file: &'a FileFacts,
        name: &'a str,
        parameter: Option<SymbolId>,
        excluded: Option<SymbolId>,
        observer: Option<&'a InvocationObserver>,
    ) -> Self {
        Self {
            file,
            name,
            parameter,
            excluded,
            observer,
            bindings: fx_map(),
            cycle: false,
        }
    }

    pub(super) fn evaluate(&mut self, shape: &Shape) -> Field {
        let field = self.field(shape);
        if self.cycle {
            Field::Unknown
        } else {
            field
        }
    }

    fn field(&mut self, shape: &Shape) -> Field {
        if self.cycle {
            return Field::Unknown;
        }
        match shape {
            Shape::Binding(symbol) if self.parameter == Some(*symbol) => Field::Present,
            Shape::Binding(symbol) if self.excluded == Some(*symbol) => Field::Absent,
            Shape::Binding(symbol) => self.binding(*symbol),
            Shape::Object(attrs) => self.object_field(attrs),
            Shape::Alternatives(arms) => {
                let first = self.field(&arms[0]);
                if first == self.field(&arms[1]) {
                    first
                } else {
                    Field::Unknown
                }
            }
            Shape::Unknown => Field::Unknown,
        }
    }

    fn object_field(&mut self, attrs: &[Attribute]) -> Field {
        let presence_only = self.parameter.is_none();
        attrs.iter().fold(Field::Absent, |previous, attribute| {
            let field = match attribute {
                Attribute::Key(key) if key == self.name => {
                    if presence_only {
                        Field::Present
                    } else {
                        Field::Replaced
                    }
                }
                Attribute::Spread { shape, .. } => self.field(shape),
                Attribute::Unknown => Field::Unknown,
                _ => Field::Absent,
            };
            field.over(previous, presence_only)
        })
    }

    fn binding(&mut self, symbol: SymbolId) -> Field {
        if let Some(result) = self.bindings.get(&symbol) {
            self.cycle |= result.is_none();
            return result.unwrap_or(Field::Unknown);
        }
        let Some(shape) = self.file.objects.get(&symbol) else {
            return Field::Unknown;
        };
        self.bindings.insert(symbol, None);
        if let Some(observer) = self.observer {
            observer.increment("cross_module.object_resolutions", 1);
        }
        let field = self.field(shape);
        if !self.cycle {
            self.bindings.insert(symbol, Some(field));
        }
        field
    }
}
