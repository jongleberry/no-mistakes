//! Read standard HTML children without treating every element as a control.

use super::props::{self, Ancestor};
use super::{Item, UnanalyzableReason};
use oxc_ast::ast::JSXElement;

pub(super) fn html_tag(tag: Option<&str>) -> Option<&'static str> {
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

    TAGS.split_ascii_whitespace().find(|t| Some(*t) == tag)
}

pub(super) fn html(tag: Option<&str>) -> bool {
    html_tag(tag).is_some()
}

impl super::Collector<'_, '_, '_> {
    pub(super) fn check_inner(
        &mut self,
        element: &JSXElement<'_>,
        outer: Ancestor,
        control: Option<Ancestor>,
    ) -> bool {
        let opening = &element.opening_element;
        let tag = props::tag_name(opening);
        let item = match control {
            Some(Ancestor::Definite(inner)) => Item::Control(inner),
            Some(_) => Item::Unanalyzable(UnanalyzableReason::UncertainHref),
            None if props::is_allowed_wrapper(tag) => return false,
            None => Item::Rendered(
                self.element(element, None),
                UnanalyzableReason::WrapperTag(tag.map(str::to_owned)),
            ),
        };
        self.record(opening.span.start, item, outer);
        true
    }
}

pub(super) fn svg_tag(tag: Option<&str>) -> Option<&'static str> {
    const TAGS: &str = concat!(
        "svg path g circle rect line ellipse polygon polyline defs clipPath desc ",
        "use symbol image text tspan textPath linearGradient radialGradient stop mask ",
        "pattern marker metadata view switch foreignObject animate animateMotion ",
        "animateTransform mpath set filter feBlend feColorMatrix feComponentTransfer ",
        "feComposite feConvolveMatrix feDiffuseLighting feDisplacementMap feDistantLight ",
        "feDropShadow feFlood feFuncA feFuncB feFuncG feFuncR feGaussianBlur feImage ",
        "feMerge feMergeNode feMorphology feOffset fePointLight feSpecularLighting ",
        "feSpotLight feTile feTurbulence",
    );
    TAGS.split_ascii_whitespace().find(|t| Some(*t) == tag)
}

pub(super) fn svg(tag: Option<&str>) -> bool {
    svg_tag(tag).is_some()
}
