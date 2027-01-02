#[derive(Clone, PartialEq, Eq)]
struct RequestClient {
    origin: PlaywrightTestOrigin,
    base: ContextBase,
    custom_fixture: Option<(String, PlaywrightFixtureKind)>,
}

#[derive(Clone, PartialEq, Eq)]
enum ContextBase {
    Project,
    Explicit(url::Url),
    Unreadable,
}

impl From<PlaywrightTestOrigin> for RequestClient {
    fn from(origin: PlaywrightTestOrigin) -> Self {
        Self {
            origin,
            base: ContextBase::Project,
            custom_fixture: None,
        }
    }
}

impl RequestClient {
    fn resolve(&self, target: PlaywrightRequestTarget) -> PlaywrightRequestTarget {
        use PlaywrightRequestTarget::{AbsoluteUrl, Relative, RootRelative, Unreadable};
        let raw = match &target {
            Relative(raw) | RootRelative(raw) => raw,
            AbsoluteUrl(raw) if raw.starts_with("//") => raw,
            // An explicit URL or the baseURL fixture is independent of the client.
            _ => return target,
        };
        match &self.base {
            ContextBase::Project => target,
            ContextBase::Unreadable => Unreadable,
            // Keep the origin for the shared project-origin check in plans and server edges.
            ContextBase::Explicit(base) => base
                .join(raw)
                .map_or(Unreadable, |url| PlaywrightRequestTarget::ContextUrl(url.into())),
        }
    }
}

fn page_request_client(
    member: &oxc_ast::ast::MemberExpression<'_>,
    bindings: &RouterBindings<'_>,
) -> Option<RequestClient> {
    if no_mistakes_ts_facts::ast::member_property_name(member).as_deref() != Some("request") {
        return None;
    }
    let Expression::Identifier(id) =
        no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers(member.object())
    else {
        return None;
    };
    if let Some(origin) = bindings.playwright_pages.get(id.name.as_str()).cloned() {
        return Some(origin.into());
    }
    bindings
        .playwright_candidate_fixtures
        .get(id.name.as_str())
        .map(|(origin, fixture)| RequestClient {
            origin: origin.clone(),
            base: ContextBase::Project,
            custom_fixture: Some((fixture.clone(), PlaywrightFixtureKind::Page)),
        })
}

fn context_base(call: &CallExpression<'_>) -> ContextBase {
    use no_mistakes_ts_facts::{ast, syntax_helpers::unwrap_ts_wrappers};
    let Some(arg) = call.arguments.first() else {
        return ContextBase::Project;
    };
    let Some(Expression::ObjectExpression(options)) = arg.as_expression().map(unwrap_ts_wrappers)
    else {
        return ContextBase::Unreadable;
    };
    for property in options.properties.iter().rev() {
        let entry = match property {
            ObjectPropertyKind::ObjectProperty(entry) => entry,
            ObjectPropertyKind::MethodProperty(method)
                if ast::property_key_name(&method.key).is_some_and(|k| k != "baseURL") =>
            {
                continue
            }
            _ => return ContextBase::Unreadable,
        };
        match ast::property_key_name(&entry.key).as_deref() {
            Some("baseURL") => {}
            Some(_) => continue,
            None => return ContextBase::Unreadable,
        }
        let raw = match unwrap_ts_wrappers(&entry.value) {
            Expression::StringLiteral(s) => ast::js_literal(s),
            Expression::TemplateLiteral(t) if t.expressions.is_empty() => {
                ast::template_quasi_text(&t.quasis[0])
            }
            _ => return ContextBase::Unreadable,
        };
        return url::Url::parse(&raw)
            .ok()
            .filter(|u| matches!(u.scheme(), "http" | "https"))
            .map_or(ContextBase::Unreadable, ContextBase::Explicit);
    }
    ContextBase::Project
}
