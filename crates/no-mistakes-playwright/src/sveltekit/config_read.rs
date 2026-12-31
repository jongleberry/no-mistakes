use super::{
    ast_nav, literals, ArrayExpressionElement, BTreeMap, BTreeSet, ConfigValue, Expression,
    ObjectExpression, SvelteKitConfig,
};

fn unwrap_object<'a>(
    obj: &'a ObjectExpression<'a>,
    bindings: &BTreeMap<String, &'a Expression<'a>>,
    key: &str,
    source: &str,
) -> Result<Option<&'a ObjectExpression<'a>>, u32> {
    match ast_nav::lookup(obj, bindings, key) {
        ast_nav::Property::Absent => Ok(None),
        ast_nav::Property::Unknown(span) | ast_nav::Property::Accessor(span) => {
            Err(ast_nav::source_line(source, span.start))
        }
        ast_nav::Property::Value(prop, _) => follow_object(&prop.value, bindings)
            .map(Some)
            .ok_or_else(|| ast_nav::source_line(source, prop.span.start)),
    }
}

pub(super) fn parse_root_object(
    root: &ObjectExpression<'_>,
    bindings: &BTreeMap<String, &Expression<'_>>,
    source: &str,
) -> SvelteKitConfig {
    let mut cfg = SvelteKitConfig {
        extensions: read_string_array_prop(root, bindings, "extensions", source),
        ..SvelteKitConfig::default()
    };
    let kit_obj = match unwrap_object(root, bindings, "kit", source) {
        Ok(None) => return cfg,
        Ok(Some(obj)) => {
            cfg.has_kit = true;
            obj
        }
        Err(line) => {
            cfg.has_kit = true;
            cfg.unreadable_config = Some(line);
            return cfg;
        }
    };
    cfg.module_extensions = read_string_array_prop(kit_obj, bindings, "moduleExtensions", source);
    match unwrap_object(kit_obj, bindings, "files", source) {
        Ok(None) => {}
        Err(line) => {
            cfg.routes_dir = ConfigValue::Unreadable(line);
            cfg.params_dir = ConfigValue::Unreadable(line);
            mark_hooks_unreadable(&mut cfg, line);
        }
        Ok(Some(files)) => {
            cfg.src_dir = read_rel_dir_prop(files, bindings, "src", source);
            cfg.routes_dir = read_rel_dir_prop(files, bindings, "routes", source);
            cfg.params_dir = read_rel_dir_prop(files, bindings, "params", source);
            match unwrap_object(files, bindings, "hooks", source) {
                Ok(None) => {}
                Err(line) => mark_hooks_unreadable(&mut cfg, line),
                Ok(Some(hooks)) => {
                    cfg.hooks_server = read_rel_dir_prop(hooks, bindings, "server", source);
                    cfg.hooks_client = read_rel_dir_prop(hooks, bindings, "client", source);
                    cfg.hooks_universal = read_rel_dir_prop(hooks, bindings, "universal", source);
                }
            }
        }
    }
    cfg.base_path = match unwrap_object(kit_obj, bindings, "paths", source) {
        Ok(None) => ConfigValue::Absent,
        Err(line) => ConfigValue::Unreadable(line),
        Ok(Some(paths)) => match ast_nav::lookup(paths, bindings, "base") {
            ast_nav::Property::Absent => ConfigValue::Absent,
            ast_nav::Property::Unknown(span) | ast_nav::Property::Accessor(span) => {
                ConfigValue::Unreadable(ast_nav::source_line(source, span.start))
            }
            ast_nav::Property::Value(prop, _) => {
                let line = ast_nav::source_line(source, prop.span.start);
                match read_string_expr(&prop.value, bindings, source) {
                    Some(path) if path.is_empty() => ConfigValue::Absent,
                    Some(path) if path.starts_with('/') && !path.ends_with('/') => {
                        ConfigValue::Known(path)
                    }
                    _ => ConfigValue::Unreadable(line),
                }
            }
        },
    };
    cfg
}

fn mark_hooks_unreadable(cfg: &mut SvelteKitConfig, line: u32) {
    cfg.hooks_server = ConfigValue::Unreadable(line);
    cfg.hooks_client = ConfigValue::Unreadable(line);
    cfg.hooks_universal = ConfigValue::Unreadable(line);
}

fn follow_alias<'a>(
    mut value: &'a Expression<'a>,
    bindings: &BTreeMap<String, &'a Expression<'a>>,
) -> Option<&'a Expression<'a>> {
    let mut seen = BTreeSet::new();
    loop {
        let inner = value.get_inner_expression();
        match inner {
            Expression::Identifier(id) => {
                if !seen.insert(id.name.as_str()) {
                    return None;
                }
                value = bindings.get(id.name.as_str())?;
            }
            _ => return Some(inner),
        }
    }
}

fn follow_object<'a>(
    value: &'a Expression<'a>,
    bindings: &BTreeMap<String, &'a Expression<'a>>,
) -> Option<&'a ObjectExpression<'a>> {
    match follow_alias(value, bindings)? {
        Expression::ObjectExpression(obj) => Some(obj),
        _ => None,
    }
}

fn read_string_expr(
    value: &Expression<'_>,
    bindings: &BTreeMap<String, &Expression<'_>>,
    source: &str,
) -> Option<String> {
    literals::optional_string(follow_alias(value, bindings)?, source)
}

fn read_rel_dir_prop(
    obj: &ObjectExpression<'_>,
    bindings: &BTreeMap<String, &Expression<'_>>,
    key: &str,
    source: &str,
) -> ConfigValue<String> {
    match ast_nav::lookup(obj, bindings, key) {
        ast_nav::Property::Absent => ConfigValue::Absent,
        ast_nav::Property::Unknown(span) | ast_nav::Property::Accessor(span) => {
            ConfigValue::Unreadable(ast_nav::source_line(source, span.start))
        }
        ast_nav::Property::Value(prop, _) => {
            let line = ast_nav::source_line(source, prop.span.start);
            read_string_expr(&prop.value, bindings, source)
                .map(|raw| {
                    no_mistakes_invocation::RepoPath::slash_portable_display(std::path::Path::new(
                        &raw,
                    ))
                    .trim_start_matches("./")
                    .trim_end_matches('/')
                    .to_string()
                })
                .filter(|s| !s.is_empty())
                .map_or(ConfigValue::Unreadable(line), ConfigValue::Known)
        }
    }
}

fn read_string_array_prop(
    obj: &ObjectExpression<'_>,
    bindings: &BTreeMap<String, &Expression<'_>>,
    key: &str,
    source: &str,
) -> ConfigValue<Vec<String>> {
    match ast_nav::lookup(obj, bindings, key) {
        ast_nav::Property::Absent => ConfigValue::Absent,
        ast_nav::Property::Unknown(span) | ast_nav::Property::Accessor(span) => {
            ConfigValue::Unreadable(ast_nav::source_line(source, span.start))
        }
        ast_nav::Property::Value(prop, _) => {
            let line = ast_nav::source_line(source, prop.span.start);
            let Some(Expression::ArrayExpression(arr)) = follow_alias(&prop.value, bindings) else {
                return ConfigValue::Unreadable(line);
            };
            let mut out = Vec::with_capacity(arr.elements.len());
            for elem in &arr.elements {
                if matches!(elem, ArrayExpressionElement::SpreadElement(_)) {
                    return ConfigValue::Unreadable(line);
                }
                let Some(s) = elem
                    .as_expression()
                    .and_then(|e| read_string_expr(e, bindings, source))
                else {
                    return ConfigValue::Unreadable(line);
                };
                out.push(s);
            }
            ConfigValue::Known(out)
        }
    }
}
