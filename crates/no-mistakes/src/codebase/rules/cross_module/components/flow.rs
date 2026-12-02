use super::super::exports::Modules;
use crate::codebase::ts_source::facts::cross_module::jsx::{
    Attribute, Component, FileFacts, Parameter, Shape, Site, Tag,
};
use crate::fx::{fx_set, FxHashSet};
use oxc_semantic::SymbolId;
use std::path::Path;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Field {
    Absent,
    Unknown,
    Present,
}

impl Field {
    fn over(self, previous: Self) -> Self {
        match (self, previous) {
            (Self::Absent, previous) => previous,
            (Self::Unknown, Self::Present) => Self::Present,
            (field, _) => field,
        }
    }
}

#[derive(Clone, Copy)]
pub(super) enum Sink<'a> {
    None,
    Unknown,
    Intrinsic(&'a Path, &'a str, u32),
}

impl Sink<'_> {
    fn merge(self, other: Self) -> Self {
        match (self, other) {
            (Self::Intrinsic(..), _) | (_, Self::None) => self,
            (Self::None, _) | (_, Self::Intrinsic(..)) => other,
            _ => Self::Unknown,
        }
    }
}

pub(super) struct Flow<'a, 'n> {
    modules: &'n Modules<'a>,
    name: &'n str,
    active: FxHashSet<(&'a Path, usize)>,
}

impl<'a, 'n> Flow<'a, 'n> {
    pub(super) fn new(modules: &'n Modules<'a>, name: &'n str) -> Self {
        Self {
            modules,
            name,
            active: fx_set(),
        }
    }

    pub(super) fn target(&mut self, file: &'a Path, tag: &'a Tag) -> Sink<'a> {
        let Some((path, component)) = super::resolve::component(self.modules, file, tag) else {
            return Sink::Unknown;
        };
        let id = (path, std::ptr::from_ref(component).addr());
        if !self.active.insert(id) {
            return Sink::Unknown;
        }
        let result = self.forward(path, component);
        self.active.remove(&id);
        result
    }

    fn forward(&mut self, path: &'a Path, component: &'a Component) -> Sink<'a> {
        let initial = if component.complete {
            Sink::None
        } else {
            Sink::Unknown
        };
        let Some(parameter) = &component.parameter else {
            return initial;
        };
        if parameter.omitted.iter().any(|key| key == self.name) {
            return initial;
        }
        let (_, facts) = self
            .modules
            .file(path)
            .expect("component comes from prepared JSX facts");
        let mut sink = initial;
        for site in &component.sites {
            sink = sink.merge(self.forward_site(path, &facts.jsx, site, parameter));
            if matches!(sink, Sink::Intrinsic(..)) {
                break;
            }
        }
        sink
    }

    fn forward_site(
        &mut self,
        path: &'a Path,
        file: &'a FileFacts,
        site: &'a Site,
        parameter: &Parameter,
    ) -> Sink<'a> {
        let forwarding = site
            .attrs
            .iter()
            .fold(Field::Absent, |field, attr| match attr {
                Attribute::Key(key) if key == self.name => Field::Absent,
                Attribute::Spread { shape, .. } => {
                    let flow = Shapes {
                        file,
                        name: self.name,
                        parameter: Some(parameter.binding),
                        excluded: None,
                    }
                    .field(shape, &mut fx_set());
                    flow.over(field)
                }

                _ => field,
            });
        match forwarding {
            Field::Absent => Sink::None,
            Field::Unknown => Sink::Unknown,
            Field::Present => match &site.tag {
                Tag::Intrinsic(tag) => Sink::Intrinsic(path, tag, site.line),
                tag => self.target(path, tag),
            },
        }
    }
}

pub(super) fn site_input(file: &FileFacts, site: &Site, name: &str) -> Field {
    site.attrs
        .iter()
        .fold(Field::Absent, |field, attr| match attr {
            Attribute::Key(key) if key == name => Field::Absent,
            Attribute::Spread { offset, shape } => Shapes {
                file,
                name,
                parameter: None,
                excluded: file.forwarding_spreads.get(offset).copied(),
            }
            .field(shape, &mut fx_set())
            .over(field),
            _ => field,
        })
}

struct Shapes<'a> {
    file: &'a FileFacts,
    name: &'a str,
    parameter: Option<SymbolId>,
    excluded: Option<SymbolId>,
}

impl Shapes<'_> {
    fn field(&self, shape: &Shape, active: &mut FxHashSet<SymbolId>) -> Field {
        match shape {
            Shape::Binding(symbol) if self.parameter == Some(*symbol) => Field::Present,
            Shape::Binding(symbol) if self.excluded == Some(*symbol) => Field::Absent,
            Shape::Binding(symbol) => self.binding(*symbol, active),
            Shape::Object(attrs) => attrs.iter().fold(Field::Absent, |field, attr| match attr {
                Attribute::Key(key) if key == self.name => {
                    if self.parameter.is_some() {
                        Field::Absent
                    } else {
                        Field::Present
                    }
                }
                Attribute::Spread { shape, .. } => self.field(shape, active).over(field),
                Attribute::Unknown => Field::Unknown.over(field),
                _ => field,
            }),
            Shape::Unknown => Field::Unknown,
        }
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
