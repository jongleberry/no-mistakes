use super::super::exports::Modules;
use crate::codebase::ts_source::facts::cross_module::jsx::{
    Attribute, Component, FileFacts, Parameter, Site, Tag,
};
use crate::fx::{fx_map, fx_set, FxHashMap, FxHashSet};
use std::path::Path;

mod shapes;
pub(super) use shapes::site_input;
use shapes::Shapes;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Field {
    Absent,
    Unknown,
    Present,
    Replaced,
}

impl Field {
    fn over(self, previous: Self, presence_only: bool) -> Self {
        match (self, previous) {
            (Self::Absent, previous) => previous,
            (Self::Unknown, Self::Present) if presence_only => Self::Present,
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
    completed: FxHashMap<(&'a Path, usize), Sink<'a>>,
    cycle_hits: usize,
}

impl<'a, 'n> Flow<'a, 'n> {
    pub(super) fn new(modules: &'n Modules<'a>, name: &'n str) -> Self {
        Self {
            modules,
            name,
            active: fx_set(),
            completed: fx_map(),
            cycle_hits: 0,
        }
    }

    pub(super) fn target(&mut self, file: &'a Path, tag: &'a Tag) -> Sink<'a> {
        let Some((path, component)) = super::resolve::component(self.modules, file, tag) else {
            return Sink::Unknown;
        };
        let id = (path, std::ptr::from_ref(component).addr());
        if let Some(&sink) = self.completed.get(&id) {
            return sink;
        }
        if !self.active.insert(id) {
            self.cycle_hits += 1;
            return Sink::Unknown;
        }
        if let Some(observer) = self.modules.observer {
            observer.increment("cross_module.component_resolutions", 1);
        }
        let cycle_hits = self.cycle_hits;
        let result = self.forward(path, component);
        self.active.remove(&id);
        if self.cycle_hits == cycle_hits {
            self.completed.insert(id, result);
        }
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
                Attribute::Key(key) if key == self.name => Field::Replaced,
                Attribute::Spread { shape, .. } => {
                    let flow = Shapes {
                        file,
                        name: self.name,
                        parameter: Some(parameter.binding),
                        excluded: None,
                    }
                    .field(shape, &mut fx_set());
                    flow.over(field, false)
                }
                _ => field,
            });
        match forwarding {
            Field::Absent | Field::Replaced => Sink::None,
            Field::Unknown => Sink::Unknown,
            Field::Present => match &site.tag {
                Tag::Intrinsic(tag) => Sink::Intrinsic(path, tag, site.line),
                tag => self.target(path, tag),
            },
        }
    }
}
