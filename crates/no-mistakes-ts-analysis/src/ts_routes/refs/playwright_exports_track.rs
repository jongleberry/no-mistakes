fn track_export_var_decl<'a>(
    var_decl: &oxc_ast::ast::VariableDeclaration<'a>,
    tracked: &mut HashMap<&'a str, ExportTrack>,
    merge_tests: &HashSet<&str>,
    exported: bool,
    out: &mut Vec<PlaywrightTestExport>,
) {
    for decl in &var_decl.declarations {
        let BindingPattern::BindingIdentifier(id) = &decl.id else {
            continue;
        };
        let Some(init) = decl.init.as_ref() else {
            continue;
        };
        let Some((origin, is_extended)) = export_expr_origin(init, tracked, merge_tests) else {
            continue;
        };
        tracked.insert(id.name.as_str(), ExportTrack::Origin(origin.clone()));
        if exported
            && (is_extended
                || origin == PlaywrightTestOrigin::Playwright
                || id.name.as_str() == "test")
        {
            out.push(PlaywrightTestExport {
                exported: id.name.to_string(),
                origin,
            });
        }
    }
}

fn export_expr_origin(
    expr: &Expression<'_>,
    tracked: &HashMap<&str, ExportTrack>,
    merge_tests: &HashSet<&str>,
) -> Option<(PlaywrightTestOrigin, bool)> {
    let inner = no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers(expr);
    match inner {
        Expression::Identifier(id) => match tracked.get(id.name.as_str())? {
            ExportTrack::Origin(origin) => Some((origin.clone(), false)),
            _ => None,
        },
        Expression::CallExpression(call) => {
            if let Expression::Identifier(id) =
                no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers(&call.callee)
            {
                if merge_tests.contains(id.name.as_str()) {
                    return Some((PlaywrightTestOrigin::Playwright, true));
                }
            }
            let member = call.callee.as_member_expression()?;
            if no_mistakes_ts_facts::ast::member_property_name(member).as_deref() != Some("extend")
            {
                return None;
            }
            export_expr_origin(member.object(), tracked, merge_tests)
                .map(|(origin, _)| (origin, true))
        }
        _ => inner.as_member_expression().and_then(|member| {
            let prop = no_mistakes_ts_facts::ast::member_property_name(member)?;
            if prop.as_ref() != "test" {
                return None;
            }
            let Expression::Identifier(id) =
                no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers(member.object())
            else {
                return None;
            };
            match tracked.get(id.name.as_str())? {
                ExportTrack::PwNamespace => Some((PlaywrightTestOrigin::Playwright, false)),
                ExportTrack::Namespace(source) => Some((
                    PlaywrightTestOrigin::Imported {
                        source: source.clone(),
                        imported: "test".to_string(),
                    },
                    false,
                )),
                ExportTrack::Origin(_) => None,
            }
        }),
    }
}
