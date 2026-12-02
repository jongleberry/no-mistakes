use super::Field;
use crate::codebase::ts_source::facts::cross_module::jsx::{Attribute, FileFacts, Shape, Site};
use crate::fx::{fx_set, FxHashSet};
use oxc_semantic::SymbolId;

pub(in crate::codebase::rules::cross_module::components) fn site_input(
    file: &FileFacts,
    site: &Site,
    name: &str,
) -> Field {
    site.attrs
        .iter()
        .fold(Field::Absent, |field, attr| match attr {
            Attribute::Key(key) if key == name => Field::Replaced,
            Attribute::Spread { offset, shape } => Shapes {
                file,
                name,
                parameter: None,
                excluded: file.forwarding_spreads.get(offset).copied(),
            }
            .field(shape, &mut fx_set())
            .over(field, true),
            _ => field,
        })
}

pub(super) struct Shapes<'a> {
    pub(super) file: &'a FileFacts,
    pub(super) name: &'a str,
    pub(super) parameter: Option<SymbolId>,
    pub(super) excluded: Option<SymbolId>,
}

impl Shapes<'_> {
    pub(super) fn field(&self, shape: &Shape, active: &mut FxHashSet<SymbolId>) -> Field {
        match shape {
            Shape::Binding(symbol) if self.parameter == Some(*symbol) => Field::Present,
            Shape::Binding(symbol) if self.excluded == Some(*symbol) => Field::Absent,
            Shape::Binding(symbol) => self.binding(*symbol, active),
            Shape::Object(attrs) => self.object_field(attrs, active),
            Shape::Unknown => Field::Unknown,
        }
    }

    fn object_field(&self, attrs: &[Attribute], active: &mut FxHashSet<SymbolId>) -> Field {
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
                Attribute::Spread { shape, .. } => self.field(shape, active),
                Attribute::Unknown => Field::Unknown,
                _ => Field::Absent,
            };
            field.over(previous, presence_only)
        })
    }

    fn binding(&self, symbol: SymbolId, active: &mut FxHashSet<SymbolId>) -> Field {
        if !active.insert(symbol) {
            return Field::Unknown;
        }
        let field = self
            .file
            .objects
            .get(&symbol)
            .map_or(Field::Unknown, |shape| self.field(shape, active));
        active.remove(&symbol);
        field
    }
}
