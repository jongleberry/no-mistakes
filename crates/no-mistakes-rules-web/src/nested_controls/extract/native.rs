//! Native descendants can be transparent to ancestry and still be interactive.

use super::props::{self, Ancestor};

mod attributes;
use attributes::{attribute, Attr};
use oxc_ast::ast::JSXOpeningElement;

pub(super) fn html(tag: Option<&str>) -> Option<&'static str> {
    const TAGS: &str = concat!(
        " a abbr address area article aside audio b base bdi bdo blockquote body br button ",
        "canvas caption cite code col colgroup data datalist dd del details dfn dialog div dl dt ",
        "em embed fieldset figcaption figure footer form h1 h2 h3 h4 h5 h6 head header hgroup ",
        "hr html i iframe img input ins kbd label legend li link main map mark menu meta meter ",
        "nav noscript object ol optgroup option output p picture pre progress q rp rt ruby s ",
        "samp script search section select selectedcontent slot small source span strong style ",
        "sub summary sup table tbody td template textarea tfoot th thead time title tr track ",
        "u ul var video wbr ",
    );
    let name = tag?;
    TAGS.split_ascii_whitespace().find(|&t| t == name)
}

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Status {
    Plain,
    Active(&'static str),
    Unknown,
}

use Status::{Active, Plain, Unknown};

fn intrinsic(opening: &JSXOpeningElement<'_>, name: &'static str) -> Status {
    match name {
        "button" => Active("button"),
        "a" => match props::classify_control(Some(name), opening) {
            Some(Ancestor::Definite(_)) => Active("a"),
            Some(_) => Unknown,
            None => Plain,
        },
        "details" | "summary" | "label" | "select" | "textarea" | "embed" | "iframe" => {
            Active(name)
        }
        "input" => match attribute(opening, "type") {
            Attr::Text(s) if s.eq_ignore_ascii_case("hidden") => Plain,
            Attr::Dynamic => Unknown,
            _ => Active("input"),
        },
        "audio" | "video" => match attribute(opening, "controls") {
            Attr::None | Attr::No | Attr::Text("") => Plain,
            Attr::Yes | Attr::Text(_) => Active(name),
            _ => Unknown,
        },
        "img" | "object" | "area" => {
            match attribute(opening, if name == "area" { "href" } else { "useMap" }) {
                Attr::None => Plain,
                Attr::Text(_) => Active(name),
                _ => Unknown,
            }
        }
        _ => Plain,
    }
}

pub(super) fn status(opening: &JSXOpeningElement<'_>, tag: &'static str) -> Status {
    let native = intrinsic(opening, tag);
    if matches!(native, Active(_)) {
        return native;
    }
    let tab = match attribute(opening, "tabIndex") {
        Attr::None => Plain,
        Attr::Number | Attr::Text(_) => Active(tag),
        _ => Unknown,
    };
    let editable = match attribute(opening, "contentEditable") {
        Attr::None | Attr::No | Attr::Text("false") => Plain,
        Attr::Yes | Attr::Text("" | "true" | "plaintext-only") => Active(tag),
        _ => Unknown,
    };
    let role = match attribute(opening, "role") {
        Attr::Text("button" | "link") => Active(tag),
        Attr::None | Attr::Text("img" | "presentation" | "none") => Plain,
        _ => Unknown,
    };
    let mut result = native;
    for state in [tab, editable, role] {
        match state {
            Active(_) => return state,
            Unknown => result = Unknown,
            Plain => {}
        }
    }
    result
}

impl super::Collector<'_, '_, '_> {
    pub(super) fn check_inner(
        &mut self,
        element: &oxc_ast::ast::JSXElement<'_>,
        outer: Ancestor,
    ) -> bool {
        use super::{Item, UnanalyzableReason};
        let opening = &element.opening_element;
        let tag = props::tag_name(opening);
        let reason = || UnanalyzableReason::WrapperTag(tag.map(str::to_owned));
        let item = match html(tag) {
            None => Item::Rendered(self.element(element, None), reason()),
            Some(tag) => match status(opening, tag) {
                Plain => return false,
                Active(inner) => Item::Control(inner),
                Unknown if tag == "a" => Item::Unanalyzable(UnanalyzableReason::UncertainHref),
                Unknown => Item::Unanalyzable(reason()),
            },
        };
        self.record(opening.span.start, item, outer);
        true
    }
}

pub(super) fn svg(tag: Option<&str>) -> Option<&'static str> {
    let name = tag?;
    "svg path g circle rect line ellipse polygon polyline defs clipPath desc"
        .split_ascii_whitespace()
        .find(|&t| t == name)
}
