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
