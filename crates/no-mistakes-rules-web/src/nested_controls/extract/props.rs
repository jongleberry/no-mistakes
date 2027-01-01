use super::native;
use oxc_ast::ast::{
    Expression, JSXAttribute, JSXAttributeItem, JSXAttributeName, JSXAttributeValue, JSXChild,
    JSXElementName, JSXExpression, JSXOpeningElement, JSXSpreadAttribute,
};

pub(crate) struct Location {
    pub(crate) line: usize,
    pub(crate) kind: Kind,
}

#[derive(PartialEq)]
pub(crate) enum Kind {
    Nested {
        inner: &'static str,
        outer: &'static str,
    },
    Unanalyzable(UnanalyzableReason),
}

#[derive(Clone, PartialEq)]
pub(crate) enum UnanalyzableReason {
    UncertainHref,
    UncertainPlacement,
    ChildExpression,
    UntracedChildren,
    ChildCall,
    ChildChoice,
    ChildField,
    InnerHtml,
    ChildSpread,
    DynamicLoad,
    UnreadGlob,
    UnfollowedDynamicLoad {
        file: String,
        line: usize,
        has_prefix: bool,
    },
    UnfollowedUnreadGlob {
        file: String,
        line: usize,
    },
    WrapperTag(Option<String>),
}

impl UnanalyzableReason {
    pub(crate) fn message(&self) -> String {
        match self {
            Self::InnerHtml => "HTML supplied by dangerouslySetInnerHTML inside a button or link cannot be proven free of nested controls. Render static JSX or suppress with a reason.".into(),
            Self::UncertainHref => "<a> has a non-literal or spread-overwritten href, so control nesting cannot be proven. Use a literal href string, remove the trailing spread, or suppress with a reason.".into(),
            Self::UncertainPlacement => "A link or button is passed to a component that may render its children inside a button or link, so control nesting cannot be proven. Pass the control as a sibling, or suppress with a reason.".into(),
            Self::ChildExpression => "JSX child expression inside a button or link cannot be proven free of nested controls. Render a string or number label, or move the unknown content beside the control.".into(),
            Self::UntracedChildren => "The callers supplying children to this button or link cannot all be checked. Render a string label prop instead of children, or move children beside the control.".into(),
            Self::ChildChoice => "A branch of this button or link label may render a control. Return text in every branch or render the conditional content beside the control.".into(),
            Self::ChildCall => "The call used as a button or link label may return a control. Return only primitive values from a named function, or move the call result beside the control.".into(),
            Self::ChildField => "The field used as a button or link label may contain a control. Pass a separate string or number prop and render it directly, or move the field beside the control.".into(),
            Self::ChildSpread => "A JSX spread may supply children inside a button or link. List the attributes explicitly and render the label as JSX text.".into(),
            Self::DynamicLoad => "Dynamic import() or require() with a non-literal specifier cannot be followed to check shared button or link components. Use a static string literal specifier or suppress with a reason.".into(),
            Self::UnreadGlob => "import.meta.glob() with unreadable patterns, options, or an unknown alias cannot be followed to check shared button or link components. Use static literal patterns and configured aliases, or suppress with a reason.".into(),
            Self::UnfollowedDynamicLoad { file, line, has_prefix: false } => format!("JSX child expression inside a button or link cannot be proven free of nested controls because a dynamic load at {file}:{line} cannot be followed. Give the load a literal path prefix, use static imports, or suppress here with a reason."),
            Self::UnfollowedDynamicLoad { file, line, has_prefix: true } => format!("JSX child expression inside a button or link cannot be proven free of nested controls because a dynamic load at {file}:{line} cannot be followed. Use static imports or literal specifiers, or suppress here with a reason."),
            Self::UnfollowedUnreadGlob { file, line } => format!("JSX child expression inside a button or link cannot be proven free of nested controls because an import.meta.glob() call at {file}:{line} cannot be read. Use static literal patterns and configured aliases, or suppress here with a reason."),
            Self::WrapperTag(Some(name)) => format!("<{name}> inside a button or link cannot be proven free of nested buttons or links. Inline the returned markup as static JSX or move the element beside the control."),
            Self::WrapperTag(None) => "Unresolved JSX element inside a button or link cannot be proven free of nested controls. Inline the returned markup as static JSX or move the element beside the control.".into(),
        }
    }
}

#[derive(Clone, Copy)]
pub(crate) enum Ancestor {
    Definite(&'static str),
    UncertainLink,
    /// Children passed to a component: its file decides what surrounds them.
    Deferred(usize),
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum HrefStatus {
    Literal,
    Absent,
    Uncertain,
}

pub(super) enum ChildrenProp<'b, 'a> {
    Absent,
    Spread(&'b JSXSpreadAttribute<'a>),
    Attribute(usize, &'b JSXAttribute<'a>),
}

pub(super) fn is_allowed_wrapper(tag: Option<&str>) -> bool {
    native::html(tag)
}

pub(super) fn has_inner_html(opening: &JSXOpeningElement<'_>) -> bool {
    opening.attributes.iter().any(|item| {
        matches!(item, JSXAttributeItem::Attribute(attr)
            if matches!(&attr.name, JSXAttributeName::Identifier(name)
                if name.name == "dangerouslySetInnerHTML"))
    })
}

pub(super) fn tag_name<'a>(opening: &'a JSXOpeningElement<'_>) -> Option<&'a str> {
    match &opening.name {
        JSXElementName::Identifier(name) => Some(name.name.as_str()),
        JSXElementName::IdentifierReference(name) => Some(name.name.as_str()),
        _ => None,
    }
}

pub(super) fn classify_control(
    tag: Option<&str>,
    opening: &JSXOpeningElement<'_>,
) -> Option<Ancestor> {
    match tag {
        Some("button") => Some(Ancestor::Definite("button")),
        Some("a") => match href_status(opening) {
            HrefStatus::Literal => Some(Ancestor::Definite("a")),
            HrefStatus::Uncertain => Some(Ancestor::UncertainLink),
            HrefStatus::Absent => None,
        },
        _ => None,
    }
}

pub(super) fn next_ancestor(
    control: Option<Ancestor>,
    ancestor: Option<Ancestor>,
) -> Option<Ancestor> {
    match (control, ancestor) {
        (Some(def @ Ancestor::Definite(_)), _) | (_, Some(def @ Ancestor::Definite(_))) => {
            Some(def)
        }
        (Some(uncertain), _) | (_, Some(uncertain)) => Some(uncertain),
        (None, None) => None,
    }
}

fn href_status(opening: &JSXOpeningElement<'_>) -> HrefStatus {
    for item in opening.attributes.iter().rev() {
        match item {
            JSXAttributeItem::SpreadAttribute(_) => return HrefStatus::Uncertain,
            JSXAttributeItem::Attribute(attribute) if matches!(&attribute.name, JSXAttributeName::Identifier(name) if name.name == "href") =>
            {
                return match &attribute.value {
                    Some(JSXAttributeValue::StringLiteral(_)) => HrefStatus::Literal,
                    Some(JSXAttributeValue::ExpressionContainer(value)) => {
                        match &value.expression {
                            JSXExpression::StringLiteral(_) => HrefStatus::Literal,
                            JSXExpression::NullLiteral(_) => HrefStatus::Absent,
                            _ => HrefStatus::Uncertain,
                        }
                    }
                    _ => HrefStatus::Uncertain,
                };
            }
            _ => {}
        }
    }
    HrefStatus::Absent
}

pub(super) fn has_effective_jsx_children(children: &[JSXChild<'_>]) -> bool {
    children.iter().any(|child| match child {
        JSXChild::Element(_) | JSXChild::Fragment(_) | JSXChild::Spread(_) => true,
        JSXChild::ExpressionContainer(container) => {
            !matches!(container.expression, JSXExpression::EmptyExpression(_))
        }
        JSXChild::Text(text) => !is_ignored_jsx_whitespace(&text.value),
    })
}

fn is_ignored_jsx_whitespace(text: &str) -> bool {
    text.is_empty() || (text.contains(['\n', '\r']) && text.trim().is_empty())
}

pub(super) fn children_prop<'b, 'a>(opening: &'b JSXOpeningElement<'a>) -> ChildrenProp<'b, 'a> {
    for (index, item) in opening.attributes.iter().enumerate().rev() {
        match item {
            JSXAttributeItem::SpreadAttribute(spread) => return ChildrenProp::Spread(spread),
            JSXAttributeItem::Attribute(attribute) if matches!(&attribute.name, JSXAttributeName::Identifier(name) if name.name == "children") =>
            {
                return ChildrenProp::Attribute(index, attribute);
            }
            _ => {}
        }
    }
    ChildrenProp::Absent
}

pub(super) fn is_safe_literal_child(expr: &Expression<'_>) -> bool {
    matches!(
        expr,
        Expression::StringLiteral(_)
            | Expression::TemplateLiteral(_)
            | Expression::NumericLiteral(_)
            | Expression::BooleanLiteral(_)
            | Expression::NullLiteral(_)
            | Expression::BigIntLiteral(_)
    )
}
