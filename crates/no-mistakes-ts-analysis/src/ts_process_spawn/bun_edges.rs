fn extract_bun_spawn_edge(
    call: &oxc_ast::ast::CallExpression<'_>,
    ctx: &SpawnContext<'_>,
) -> Option<SpawnEdge> {
    let first = call.arguments.first()?.as_expression()?;
    let (array, cwd) = match unwrap_ts_wrappers(first) {
        Expression::ArrayExpression(arr) => (arr, extract_cwd_from_opts(&call.arguments, 1)),
        Expression::ObjectExpression(obj) => {
            let cmd_arr = obj.properties.iter().find_map(|prop| {
                let ObjectPropertyKind::ObjectProperty(p) = prop else {
                    return None;
                };
                let is_cmd = matches!(&p.key, PropertyKey::StaticIdentifier(id) if id.name.as_str() == "cmd");
                is_cmd.then(|| match unwrap_ts_wrappers(&p.value) {
                    Expression::ArrayExpression(arr) => Some(arr),
                    _ => None,
                })?
            })?;
            (cmd_arr, extract_cwd_from_opts(&call.arguments, 0))
        }
        _ => return None,
    };
    let tokens: Vec<String> = array
        .elements
        .iter()
        .filter_map(|el| el.as_expression().and_then(string_or_template_literal))
        .collect();
    let file_token = shell_entry_token(tokens.iter().map(String::as_str))?;
    let entry = resolve_entry_file_inner(
        file_token,
        cwd.as_deref(),
        ctx.file_path,
        ctx.root,
        ctx.visible_files,
    )?;
    Some(SpawnEdge {
        spawner: ctx.file_path.to_path_buf(),
        entry,
    })
}

fn extract_bun_shell_chain<'a>(
    call: &'a oxc_ast::ast::CallExpression<'a>,
    semantic: Option<&oxc_semantic::Semantic<'_>>,
) -> Option<(
    &'a oxc_ast::ast::TaggedTemplateExpression<'a>,
    Option<String>,
)> {
    let mut cwd_calls = Vec::new();
    let mut current_callee = unwrap_ts_wrappers(&call.callee);
    let mut current_args = &call.arguments;
    loop {
        let Expression::StaticMemberExpression(member) = current_callee else {
            return None;
        };
        if member.property.name == "cwd" {
            cwd_calls.push(string_or_template_arg(current_args, 0));
        }
        match unwrap_ts_wrappers(&member.object) {
            Expression::TaggedTemplateExpression(tagged) => {
                if resolve_bun_callee(semantic, &tagged.tag, 0) != Some(BunCallee::Shell) {
                    return None;
                }
                return Some((tagged, cwd_calls.into_iter().find_map(|c| c)));
            }
            Expression::CallExpression(inner) => {
                current_callee = unwrap_ts_wrappers(&inner.callee);
                current_args = &inner.arguments;
            }
            _ => return None,
        }
    }
}

fn resolve_bun_template(
    template: &oxc_ast::ast::TemplateLiteral<'_>,
    cwd: Option<&str>,
    file_path: &Path,
    root: &Path,
    visible_files: Option<&dyn crate::ts_resolver::VisiblePathLookup>,
) -> Option<PathBuf> {
    // Only whitespace authored in a quasi separates arguments.
    let mut words = Vec::new();
    let mut word = String::new();
    for (index, quasi) in template.quasis.iter().enumerate() {
        quasi.value.cooked?;
        for ch in no_mistakes_ts_facts::ast::template_quasi_text(quasi).chars() {
            if ch.is_whitespace() {
                if !word.is_empty() {
                    words.push(std::mem::take(&mut word));
                }
            } else {
                word.push(ch);
            }
        }
        if let Some(expr) = template.expressions.get(index) {
            match unwrap_ts_wrappers(expr) {
                Expression::TemplateLiteral(inner) if inner.expressions.is_empty() => {
                    word.push_str(&template_literal_text(inner));
                }
                _ => word.push_str(literal_string(expr).as_deref().unwrap_or("$__expr")),
            }
        }
    }
    words.push(word);
    let token = shell_entry_token(words.iter().map(String::as_str))?;
    resolve_entry_file_inner(token, cwd, file_path, root, visible_files)
}
