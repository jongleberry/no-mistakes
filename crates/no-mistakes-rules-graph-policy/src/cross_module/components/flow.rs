use super::super::exports::Modules;
use no_mistakes_core::codebase::ts_source::facts::cross_module::jsx::{
    Attribute, Component, FileFacts, Parameter, Site, Tag,
};
use no_mistakes_core::fx::{fx_map, FxHashMap};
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
    Unresolved,
    Unknown,
    Intrinsic(&'a Path, &'a str, u32),
}

impl Sink<'_> {
    fn merge(self, other: Self) -> Self {
        match (self, other) {
            (Self::Intrinsic(..), _) | (_, Self::None) => self,
            (Self::None, _) | (_, Self::Intrinsic(..)) => other,
            (_, Self::Unresolved) | (Self::Unresolved, _) => Self::Unresolved,
            _ => Self::Unknown,
        }
    }
}

#[derive(Clone, Copy)]
enum Visit {
    Active,
    Complete,
}

pub(super) struct Flow<'a, 'n> {
    modules: &'n Modules<'a>,
    name: &'n str,
    pub(super) through_component: bool,
    visits: FxHashMap<(&'a Path, usize), Visit>,
}

impl<'a, 'n> Flow<'a, 'n> {
    pub(super) fn new(modules: &'n Modules<'a>, name: &'n str) -> Self {
        Self {
            modules,
            name,
            through_component: false,
            visits: fx_map(),
        }
    }

    pub(super) fn target(&mut self, file: &'a Path, tag: &'a Tag) -> Sink<'a> {
        let Some((path, component)) = super::resolve::component(self.modules, file, tag) else {
            return Sink::Unresolved;
        };
        let id = (path, std::ptr::from_ref(component).addr());
        match self.visits.get(&id) {
            Some(Visit::Active) => return Sink::Unknown,
            Some(Visit::Complete) => return Sink::None,
            None => self.visits.insert(id, Visit::Active),
        };
        if let Some(observer) = self.modules.observer {
            observer.increment("cross_module.component_resolutions", 1);
        }
        let result = self.forward(path, component);
        self.visits.insert(id, Visit::Complete);
        result
    }

    fn forward(&mut self, path: &'a Path, component: &'a Component) -> Sink<'a> {
        let accounted = component
            .selected_keys
            .as_ref()
            .is_some_and(|keys| !keys.iter().any(|key| key == self.name));
        let initial = if component.complete || accounted {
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
        let (_, jsx) = self
            .modules
            .jsx(path)
            .expect("component comes from prepared JSX facts");
        let mut sink = initial;
        for site in &component.sites {
            sink = sink.merge(self.forward_site(path, jsx, site, parameter));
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
                    let flow = Shapes::new(
                        file,
                        self.name,
                        Some(parameter.binding),
                        None,
                        self.modules,
                        path,
                    )
                    .evaluate(shape);
                    flow.over(field, false)
                }
                _ => field,
            });
        match forwarding {
            Field::Absent | Field::Replaced => Sink::None,
            Field::Unknown => Sink::Unknown,
            Field::Present => match &site.tag {
                Tag::Intrinsic(tag) => Sink::Intrinsic(path, tag, site.line),
                tag => {
                    let sink = self.target(path, tag);
                    self.through_component |= matches!(sink, Sink::Intrinsic(..));
                    sink
                }
            },
        }
    }
}
