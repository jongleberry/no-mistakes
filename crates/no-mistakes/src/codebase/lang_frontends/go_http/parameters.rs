pub(super) fn mux_verb(name: &str) -> Option<&'static str> {
    match name {
        "Get" | "GET" => Some("GET"),
        "Post" | "POST" => Some("POST"),
        "Put" | "PUT" => Some("PUT"),
        "Patch" | "PATCH" => Some("PATCH"),
        "Delete" | "DELETE" => Some("DELETE"),
        "Head" | "HEAD" => Some("HEAD"),
        "Options" | "OPTIONS" => Some("OPTIONS"),
        "Connect" | "CONNECT" => Some("CONNECT"),
        "Trace" | "TRACE" => Some("TRACE"),
        _ => None,
    }
}

pub(super) fn parse_go_pattern(raw: &str) -> Option<(String, String)> {
    let trimmed = raw.trim();
    if let Some((verb, rest)) = trimmed.split_once(char::is_whitespace) {
        if matches!(
            verb,
            "GET" | "POST" | "PUT" | "PATCH" | "DELETE" | "HEAD" | "OPTIONS" | "CONNECT" | "TRACE"
        ) {
            let path = rest.trim();
            if path.starts_with('/') {
                return Some((normalize_http_method(verb), path.to_string()));
            }
            return None;
        }
    }
    trimmed
        .starts_with('/')
        .then(|| ("*".to_string(), trimmed.to_string()))
}

pub(super) fn is_router_type(raw: &str) -> bool {
    let cleaned = raw.trim().trim_start_matches('*');
    let short = cleaned.rsplit('.').next().unwrap_or(cleaned);
    matches!(
        cleaned,
        "http.ServeMux"
            | "http.Handler"
            | "chi.Router"
            | "chi.Mux"
            | "gin.Engine"
            | "gin.IRouter"
            | "gin.IRoutes"
            | "gin.RouterGroup"
            | "echo.Echo"
            | "echo.Group"
            | "fiber.App"
            | "fiber.Router"
    ) || matches!(
        short,
        "Router" | "ServeMux" | "RouterGroup" | "Engine" | "Echo" | "Group" | "App"
    )
}

pub(super) fn seed_params(func: Node<'_>, source: &str) -> HashMap<String, RouterState> {
    let mut env = HashMap::new();
    if func.kind() == "method_declaration" {
        if let Some(recv) = func.child_by_field_name("receiver") {
            for param in recv.named_children(&mut recv.walk()) {
                let declared = param
                    .child_by_field_name("type")
                    .map_or(RouterState::NotRouter, |ty| {
                        super::fields::declared_router(&source[ty.byte_range()])
                    });
                for name in param.children_by_field_name("name", &mut param.walk()) {
                    env.insert(source[name.byte_range()].to_owned(), declared.clone());
                }
            }
        }
    }
    let Some(params) = func.child_by_field_name("parameters") else {
        return env;
    };
    let mut index = 0;
    for param in params.named_children(&mut params.walk()) {
        let variadic = param.kind() == "variadic_parameter_declaration";
        if !variadic && param.kind() != "parameter_declaration" {
            continue;
        }
        let declared = param
            .child_by_field_name("type")
            .map_or(RouterState::NotRouter, |ty| {
                super::fields::declared_router(&source[ty.byte_range()])
            });
        let mut count = 0;
        for name in param.children_by_field_name("name", &mut param.walk()) {
            let state = if matches!(declared, RouterState::NotRouter) {
                RouterState::NotRouter
            } else if variadic {
                RouterState::Variadic(index)
            } else {
                RouterState::Parameter(index + count, Box::new(declared.clone()))
            };
            env.insert(source[name.byte_range()].to_owned(), state);
            count += 1;
        }
        index += count.max(1);
    }
    env
}

impl RouterState {
    pub(super) fn slot(&self) -> Option<usize> {
        match self {
            Self::Parameter(i, _) => Some(*i),
            _ => None,
        }
    }

    pub(super) fn concrete(&self) -> &Self {
        if let Self::Parameter(_, base) = self {
            base
        } else {
            self
        }
    }

    pub(super) fn prefix(&self) -> Option<&str> {
        match self.concrete() {
            Self::Prefix(p) | Self::PartialGroup(p) => Some(p),
            Self::UnknownParameter => Some(""),
            _ => None,
        }
    }
}

fn variadic_slot(start: usize, offset: usize) -> RouterState {
    start
        .checked_add(offset)
        .map_or(RouterState::UnknownParameter, |i| {
            RouterState::Parameter(i, Box::new(RouterState::PartialGroup(String::new())))
        })
}

// A forwarded spread stands for the remaining positions in the caller.
pub(super) fn argument(args: &[RouterState], index: usize) -> RouterState {
    if let Some((last, leading)) = args.split_last() {
        if let Some(offset) = index.checked_sub(leading.len()) {
            match last {
                RouterState::Variadic(start) => return variadic_slot(*start, offset),
                RouterState::Bound(tail) => return argument(tail, offset),
                _ => {}
            }
        }
    }
    args.get(index)
        .cloned()
        .unwrap_or(RouterState::UnknownParameter)
}

impl GoHelper<'_> {
    pub(super) fn bind(&self, args: &[RouterState]) -> HashMap<String, RouterState> {
        self.params
            .iter()
            .map(|(name, state)| {
                let value = match state {
                    RouterState::Parameter(i, _) => argument(args, *i),
                    RouterState::Variadic(start) => {
                        RouterState::Bound(args.get(*start..).unwrap_or_default().to_vec())
                    }
                    _ => RouterState::NotRouter,
                };
                (name.clone(), value)
            })
            .collect()
    }
}

fn indexed_group(expr: Node<'_>, source: &str, env: &HashMap<String, RouterState>) -> RouterState {
    let Some(operand) = expr.child_by_field_name("operand") else {
        return RouterState::NotRouter;
    };
    let groups = eval_receiver(operand, source, env);
    let index = expr
        .child_by_field_name("index")
        .and_then(|n| source[n.byte_range()].parse::<usize>().ok());
    match groups {
        RouterState::Variadic(start) => {
            index.map_or(RouterState::UnknownParameter, |i| variadic_slot(start, i))
        }
        RouterState::Bound(args) => {
            index.map_or(RouterState::UnknownParameter, |i| argument(&args, i))
        }
        _ => RouterState::NotRouter,
    }
}
