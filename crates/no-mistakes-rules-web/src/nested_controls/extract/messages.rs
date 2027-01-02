//! Diagnostic messages for unanalyzable nested-control shapes.

use super::props::UnanalyzableReason;

impl UnanalyzableReason {
    pub(crate) fn message(&self) -> String {
        match self {
            Self::InnerHtml => "HTML supplied by dangerouslySetInnerHTML inside a button or link cannot be proven free of nested controls. Render static JSX or suppress with a reason.".into(),
            Self::UncertainHref => "<a> has a non-literal or spread-overwritten href, so control nesting cannot be proven. Use a literal href string, remove the trailing spread, or suppress with a reason.".into(),
            Self::UncertainPlacement => "A link or button is passed to a component that may render its children inside a button or link, so control nesting cannot be proven. Pass the control as a sibling, or suppress with a reason.".into(),
            Self::UncertainInteractivePlacement => "An interactive descendant is passed to a component that may render its children inside a button or link, so interactive descendant nesting cannot be proven. Pass the descendant as a sibling, or suppress with a reason.".into(),
            Self::UncertainInteractive(u) => u.message(),
            Self::ChildValue(value) => format!("Cannot prove what `{value}` renders inside this button or link. Pass a string or number label and move other content beside the control."),
            Self::ChildExpression => "Cannot prove what all callers pass as `children` inside this button or link. Accept a string label or move `children` beside the control.".into(),
            Self::ChildSpread(value) => format!("Cannot prove what children `{value}` supplies inside this button or link. List the props explicitly and render a text label as children."),
            Self::DynamicLoad => "Dynamic import() or require() with a non-literal specifier cannot be followed to check shared button or link components. Use a static string literal specifier or suppress with a reason.".into(),
            Self::UnreadGlob => "import.meta.glob() with unreadable patterns, options, or an unknown alias cannot be followed to check shared button or link components. Use static literal patterns and configured aliases, or suppress with a reason.".into(),
            Self::UnfollowedDynamicLoad { file, line, has_prefix: false } => format!("JSX child expression inside a button or link cannot be proven free of nested controls because a dynamic load at {file}:{line} cannot be followed. Give the load a literal path prefix, use static imports, or suppress here with a reason."),
            Self::UnfollowedDynamicLoad { file, line, has_prefix: true } => format!("JSX child expression inside a button or link cannot be proven free of nested controls because a dynamic load at {file}:{line} cannot be followed. Use static imports or literal specifiers, or suppress here with a reason."),
            Self::UnfollowedUnreadGlob { file, line } => format!("JSX child expression inside a button or link cannot be proven free of nested controls because an import.meta.glob() call at {file}:{line} cannot be read. Use static literal patterns and configured aliases, or suppress here with a reason."),
            Self::WrapperTag(Some(name)) => format!("<{name}> inside a button or link cannot be proven free of nested buttons or links. Use a supported native wrapper, move controls to siblings, or suppress with a reason."),
            Self::WrapperTag(None) => "Unresolved JSX element inside a button or link cannot be proven free of nested controls. Use a supported native wrapper, move controls to siblings, or suppress with a reason.".into(),
        }
    }
}
