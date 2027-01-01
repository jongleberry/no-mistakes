use super::super::pattern_arrays::sources::of_include;
use super::{shared, Ctx, Expression, ObjectPropertyKind};
use crate::codebase::ts_source::unwrap_ts_wrappers;
use crate::integration_tests::test_config::vitest::options::{
    AliasEntry, AliasFind, VitestAliases,
};
use crate::integration_tests::test_config::vitest::ListSource;
use no_mistakes_testing_engine::vitest_project_merge::RuntimeAliases;

/// A spread or computed key can replace an earlier mapping.
pub(super) fn read(
    value: &Expression<'_>,
    ctx: &Ctx<'_, '_>,
    sources: &mut Vec<ListSource>,
) -> VitestAliases {
    let value = tracked(value, ctx, sources);
    let Expression::ObjectExpression(resolve) = unwrap_ts_wrappers(value) else {
        return VitestAliases::unknown();
    };
    let mut aliases = VitestAliases::empty_vite();
    for field in &resolve.properties {
        let ObjectPropertyKind::ObjectProperty(field) = field else {
            return VitestAliases::unknown();
        };
        let Some(name) = field.key.static_name() else {
            return VitestAliases::unknown();
        };
        if name != "alias" {
            continue;
        }
        aliases = read_map(&field.value, ctx, sources);
    }
    aliases
}

pub(super) fn read_map(
    value: &Expression<'_>,
    ctx: &Ctx<'_, '_>,
    sources: &mut Vec<ListSource>,
) -> VitestAliases {
    let value = tracked(value, ctx, sources);
    if let Expression::ArrayExpression(list) = unwrap_ts_wrappers(value) {
        return read_array(list, ctx, sources).unwrap_or_else(|()| VitestAliases::unknown());
    }
    let Expression::ObjectExpression(map) = unwrap_ts_wrappers(value) else {
        return VitestAliases::unknown();
    };
    read_object(map, ctx, sources).unwrap_or_else(|()| VitestAliases::unknown())
}

fn read_object(
    map: &oxc_ast::ast::ObjectExpression<'_>,
    ctx: &Ctx<'_, '_>,
    sources: &mut Vec<ListSource>,
) -> Result<VitestAliases, ()> {
    let mut pairs: Vec<(String, String)> = Vec::new();
    let mut entries: Vec<AliasEntry> = Vec::new();
    for property in &map.properties {
        let ObjectPropertyKind::ObjectProperty(property) = property else {
            return Err(());
        };
        let key = property.key.static_name().ok_or(())?;
        let value = tracked(&property.value, ctx, sources);
        let key = key.as_str().ok_or(())?;
        let target = no_mistakes_invocation::RepoPath::slash_os_display(
            &super::super::config_root::config_root(value, ctx)?.ok_or(())?,
        );
        // Object assignment replaces the value without moving the key past
        // overlapping prefixes. Separate alias maps still use runner precedence.
        if let Some((_, previous)) = pairs.iter_mut().find(|(name, _)| name == key) {
            *previous = target.clone();
            if let Some(entry) = entries
                .iter_mut()
                .find(|entry| matches!(&entry.find, AliasFind::Prefix(name) if name == key))
            {
                entry.target = target;
            }
        } else {
            pairs.push((key.to_owned(), target.clone()));
            entries.push(AliasEntry {
                find: AliasFind::Prefix(key.to_owned()),
                target,
            });
        }
    }
    Ok(VitestAliases {
        runtime: RuntimeAliases::Vite(pairs),
        entries,
    })
}

fn read_array(
    list: &oxc_ast::ast::ArrayExpression<'_>,
    ctx: &Ctx<'_, '_>,
    sources: &mut Vec<ListSource>,
) -> Result<VitestAliases, ()> {
    let mut pairs = Vec::new();
    let mut entries = Vec::new();
    let mut has_regex = false;
    for element in &list.elements {
        let expr = element.as_expression().ok_or(())?;
        let Expression::ObjectExpression(entry) = unwrap_ts_wrappers(tracked(expr, ctx, sources))
        else {
            return Err(());
        };
        let mut find = None;
        let mut replacement = None;
        for property in &entry.properties {
            let ObjectPropertyKind::ObjectProperty(property) = property else {
                return Err(());
            };
            match property.key.static_name().ok_or(())?.as_str().ok_or(())? {
                "find" => find = Some(read_find(&property.value, ctx, sources)?),
                "replacement" => {
                    let value = tracked(&property.value, ctx, sources);
                    let target = super::super::config_root::config_root(value, ctx)?.ok_or(())?;
                    replacement = Some(no_mistakes_invocation::RepoPath::slash_os_display(&target));
                }
                "customResolver" => {}
                _ => return Err(()),
            }
        }
        let find = find.ok_or(())?;
        let target = replacement.ok_or(())?;
        match &find {
            AliasFind::Prefix(key) => pairs.push((key.clone(), target.clone())),
            AliasFind::Regex(_) => has_regex = true,
        }
        entries.push(AliasEntry { find, target });
    }
    let runtime = if has_regex {
        RuntimeAliases::Unknown
    } else {
        RuntimeAliases::Vite(pairs)
    };
    Ok(VitestAliases { runtime, entries })
}

fn read_find(
    expr: &Expression<'_>,
    ctx: &Ctx<'_, '_>,
    sources: &mut Vec<ListSource>,
) -> Result<AliasFind, ()> {
    match unwrap_ts_wrappers(tracked(expr, ctx, sources)) {
        Expression::StringLiteral(key) => {
            Ok(AliasFind::Prefix(crate::ast::js_literal(key).into_owned()))
        }
        Expression::RegExpLiteral(rx) if rx.regex.flags.is_empty() => {
            let pattern = rx.regex.pattern.text.as_str();
            regress::Regex::new(pattern).map_err(|_| ())?;
            Ok(AliasFind::Regex(pattern.to_owned()))
        }
        _ => Err(()),
    }
}

fn tracked<'a>(
    value: &'a Expression<'a>,
    ctx: &Ctx<'a, '_>,
    sources: &mut Vec<ListSource>,
) -> &'a Expression<'a> {
    let source = of_include(value, ctx);
    if !source.names.is_empty() {
        sources.push(source);
    }
    shared::expression_value(value, &ctx.bindings)
}
