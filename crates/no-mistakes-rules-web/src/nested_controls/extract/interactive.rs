//! Classification of interactive, focusable, and editable HTML/SVG descendants.

mod attrs;
mod universal;

use super::bindings::symbol;
use super::facts::Item;
use super::native;
use super::props::Ancestor;
use super::Collector;
use oxc_ast::ast::{Expression, JSXAttributeItem, JSXAttributeName, JSXOpeningElement};
use oxc_semantic::Scoping;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Interactive {
    Tag(&'static str),
    TagAttr(&'static str, &'static str),
    Role(&'static str, &'static str),
    TabIndex(&'static str),
    ContentEditable(&'static str),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct UncertainInteractive {
    pub(crate) tag: &'static str,
    pub(crate) attr: &'static str,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum InteractiveStatus {
    Definite(Interactive),
    Uncertain(UncertainInteractive),
}

impl Interactive {
    pub(crate) fn describe(self) -> String {
        match self {
            Self::Tag(t) => format!("<{t}>"),
            Self::TagAttr(t, a) => format!("<{t} {a}>"),
            Self::Role(t, r) => format!("<{t} role=\"{r}\">"),
            Self::TabIndex(t) => format!("<{t} tabIndex>"),
            Self::ContentEditable(t) => format!("<{t} contentEditable>"),
        }
    }

    pub(crate) fn finding_message(self, outer: &str) -> String {
        format!(
            "{} is nested inside <{outer}>. Move the interactive descendant outside the outer control and render them as sibling elements.",
            self.describe()
        )
    }
}

impl UncertainInteractive {
    pub(crate) fn message(self) -> String {
        format!(
            "<{}> has a dynamic or spread-overwritten {} attribute inside a button or link, so interactive descendant nesting cannot be proven. Use a static non-interactive value, remove the trailing spread, or suppress with a reason.",
            self.tag, self.attr
        )
    }
}

const INTERACTIVE_ROLES: &[&str] = &[
    "button",
    "checkbox",
    "combobox",
    "grid",
    "gridcell",
    "link",
    "listbox",
    "menu",
    "menubar",
    "menuitem",
    "menuitemcheckbox",
    "menuitemradio",
    "option",
    "radio",
    "radiogroup",
    "scrollbar",
    "searchbox",
    "slider",
    "spinbutton",
    "switch",
    "tab",
    "tablist",
    "textbox",
    "tree",
    "treegrid",
    "treeitem",
];

pub(super) fn interactive_role(token: &str) -> Option<&'static str> {
    INTERACTIVE_ROLES
        .iter()
        .copied()
        .find(|role| token.eq_ignore_ascii_case(role))
}

pub(super) fn is_unshadowed_undefined(expr: &Expression<'_>, scoping: &Scoping) -> bool {
    matches!(
        expr.get_inner_expression(),
        Expression::Identifier(id) if id.name == "undefined" && symbol(scoping, id).is_none()
    )
}

pub(super) fn attr_matches(item: &JSXAttributeItem<'_>, names: &[&str]) -> bool {
    matches!(
        item,
        JSXAttributeItem::Attribute(attr)
            if matches!(&attr.name, JSXAttributeName::Identifier(name)
                if names.contains(&name.name.as_str()))
    )
}

pub(super) fn classify(
    tag: Option<&str>,
    opening: &JSXOpeningElement<'_>,
    scoping: &Scoping,
) -> Option<InteractiveStatus> {
    let tag = native::html_tag(tag).or_else(|| native::svg_tag(tag))?;
    if matches!(
        tag,
        "select" | "textarea" | "details" | "summary" | "label" | "embed" | "iframe"
    ) {
        return Some(InteractiveStatus::Definite(Interactive::Tag(tag)));
    }
    let mut uncertain = None;
    for status in [
        attrs::check_tag_conditional(tag, opening, scoping),
        universal::check_role(tag, opening, scoping),
        universal::check_tab_index(tag, opening, scoping),
        universal::check_content_editable(tag, opening, scoping),
    ]
    .into_iter()
    .flatten()
    {
        match status {
            def @ InteractiveStatus::Definite(_) => return Some(def),
            u @ InteractiveStatus::Uncertain(_) => {
                uncertain.get_or_insert(u);
            }
        }
    }
    uncertain
}

impl Collector<'_, '_, '_> {
    pub(super) fn check_interactive_inner(
        &mut self,
        tag: Option<&str>,
        opening: &JSXOpeningElement<'_>,
        ancestor: Option<Ancestor>,
        control: Option<Ancestor>,
    ) -> bool {
        let Some(outer) = ancestor else {
            return false;
        };
        if matches!(tag, Some("svg" | "math")) || matches!(control, Some(Ancestor::Definite(_))) {
            return false;
        }
        match classify(tag, opening, self.scoping) {
            Some(InteractiveStatus::Definite(kind)) => {
                self.record(opening.span.start, Item::Interactive(kind), outer);
                true
            }
            Some(InteractiveStatus::Uncertain(u)) if control.is_none() => {
                self.record(opening.span.start, Item::UncertainInteractive(u), outer);
                true
            }
            _ => false,
        }
    }
}
