use crate::playwright_config::{
    ast_nav, literals,
    writes::{exclude_config_writes_for_keys, MountWrites},
};
use oxc_ast::ast::{ArrayExpressionElement, Expression, ObjectExpression, Program};
use oxc_span::GetSpan;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

pub const SVELTE_CONFIG_NAMES: &[&str] = &[
    "svelte.config.js",
    "svelte.config.mjs",
    "svelte.config.cjs",
    "svelte.config.ts",
    "svelte.config.mts",
    "svelte.config.cts",
];

pub fn is_config_file(path: &Path) -> bool {
    path.file_name()
        .and_then(|name| name.to_str())
        .is_some_and(|name| SVELTE_CONFIG_NAMES.contains(&name))
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum ConfigValue<T> {
    #[default]
    Absent,
    Known(T),
    Unreadable(u32),
}

impl<T> ConfigValue<T> {
    fn unreadable_line(&self) -> Option<u32> {
        match self {
            Self::Unreadable(line) => Some(*line),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SvelteKitConfig {
    pub has_kit: bool,
    pub src_dir: ConfigValue<String>,
    pub routes_dir: ConfigValue<String>,
    pub base_path: ConfigValue<String>,
    pub hooks_server: ConfigValue<String>,
    pub hooks_client: ConfigValue<String>,
    pub hooks_universal: ConfigValue<String>,
    pub params_dir: ConfigValue<String>,
    pub extensions: ConfigValue<Vec<String>>,
    pub module_extensions: ConfigValue<Vec<String>>,
    pub unreadable_config: Option<u32>,
    pub unreadable_reason: Option<String>,
}

impl SvelteKitConfig {
    pub fn unreadable_parse(line: u32) -> Self {
        Self {
            has_kit: false,
            unreadable_config: Some(line),
            ..Self::default()
        }
    }

    pub fn effective_src_dir(&self) -> Option<&str> {
        if self.unreadable_config.is_some() {
            return None;
        }
        match &self.src_dir {
            ConfigValue::Absent => Some("src"),
            ConfigValue::Known(dir) => Some(dir.as_str()),
            ConfigValue::Unreadable(_) => None,
        }
    }

    pub fn effective_routes_dir(&self) -> Option<String> {
        match &self.routes_dir {
            ConfigValue::Known(dir) => self.unreadable_config.is_none().then(|| dir.clone()),
            ConfigValue::Absent => Some(format!("{}/routes", self.effective_src_dir()?)),
            ConfigValue::Unreadable(_) => None,
        }
    }

    pub fn effective_base_path(&self) -> ConfigValue<String> {
        if let Some(line) = self.unreadable_config {
            return ConfigValue::Unreadable(line);
        }
        self.base_path.clone()
    }

    pub fn effective_hooks(
        &self,
    ) -> (
        ConfigValue<String>,
        ConfigValue<String>,
        ConfigValue<String>,
    ) {
        let fallback = || {
            self.src_dir
                .unreadable_line()
                .or(self.unreadable_config)
                .unwrap_or(1)
        };
        let resolve = |val: &ConfigValue<String>, suffix: &str| match val {
            ConfigValue::Known(p) => ConfigValue::Known(p.clone()),
            ConfigValue::Unreadable(line) => ConfigValue::Unreadable(*line),
            ConfigValue::Absent => self.effective_src_dir().map_or_else(
                || ConfigValue::Unreadable(fallback()),
                |s| ConfigValue::Known(format!("{s}/{suffix}")),
            ),
        };
        (
            resolve(&self.hooks_server, "hooks.server"),
            resolve(&self.hooks_client, "hooks.client"),
            resolve(&self.hooks_universal, "hooks"),
        )
    }

    pub fn effective_params_dir(&self) -> ConfigValue<String> {
        match &self.params_dir {
            ConfigValue::Known(p) => ConfigValue::Known(p.clone()),
            ConfigValue::Unreadable(line) => ConfigValue::Unreadable(*line),
            ConfigValue::Absent => match self.effective_src_dir() {
                Some(src) => ConfigValue::Known(format!("{src}/params")),
                None => ConfigValue::Unreadable(
                    self.src_dir
                        .unreadable_line()
                        .or(self.unreadable_config)
                        .unwrap_or(1),
                ),
            },
        }
    }

    pub fn component_extensions(&self) -> Vec<&str> {
        match &self.extensions {
            ConfigValue::Known(exts) if !exts.is_empty() => {
                exts.iter().map(String::as_str).collect()
            }
            _ => vec![".svelte"],
        }
    }

    pub fn module_extensions(&self) -> Vec<&str> {
        match &self.module_extensions {
            ConfigValue::Known(exts) if !exts.is_empty() => {
                exts.iter().map(String::as_str).collect()
            }
            _ => vec![".js", ".ts"],
        }
    }
}

#[path = "config_summary.rs"]
mod summary;

pub fn parse_config_from_program(program: &Program<'_>, source: &str) -> SvelteKitConfig {
    let mut bindings = ast_nav::mount_bindings(program);
    let written = exclude_config_writes_for_keys(program, &mut bindings, &["kit", "extensions"]);
    let mut evidence = None;
    let Some((root, shadowed)) = ast_nav::mount_object(program, &bindings, &written, &mut evidence)
    else {
        let line = evidence
            .map(|start| ast_nav::source_line(source, start))
            .or_else(|| crate::playwright_config::imported_default_line(program, &bindings, source))
            .or_else(|| {
                ast_nav::export_expression(program)
                    .map(|expr| ast_nav::source_line(source, expr.span().start))
            });
        return line.map_or_else(SvelteKitConfig::default, SvelteKitConfig::unreadable_parse);
    };
    if shadowed {
        bindings.clear();
    }
    parse_root_object(root, &bindings, &written, source)
}

#[path = "config_read.rs"]
mod read;
use read::parse_root_object;
