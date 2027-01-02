use super::super::shared::Target;
use super::next::is_default_value;
use crate::codebase::package_deps::ALL_DEPENDENCY_FIELDS;
use crate::codebase::ts_resolver::{normalize_path, TsConfigCatalog};
use crate::codebase::ts_symbols::Export;
use std::path::Path;

#[derive(Default)]
pub(super) struct Extension {
    vscode: bool,
    wxt: bool,
    unknown_host: bool,
    unknown_background: bool,
}

fn lifecycle(export: &Export) -> bool {
    !export.is_type_only
        && !is_default_value(export)
        && matches!(export.name.as_str(), "activate" | "deactivate")
}

impl Extension {
    pub(super) fn apply(&self, export: Option<&Export>, row: &mut super::DeadResult) {
        let Some(export) = export else { return };
        row.uncertain |= !row.referenced
            && ((self.unknown_host && lifecycle(export))
                || (self.unknown_background && is_default_value(export)));
        let Some(reason) = self.reason(export) else {
            return;
        };
        row.uncertain |= !row.referenced && reason == "wxt-background";
        if row.reason.is_some() {
            row.additional_reasons.push(reason);
        } else {
            row.reason = Some(reason);
        }
    }

    fn reason(&self, export: &Export) -> Option<&'static str> {
        if self.vscode && lifecycle(export) {
            return Some("vscode-extension");
        }
        (self.wxt && is_default_value(export)).then_some("wxt-background")
    }
}

pub(super) fn classify(
    target: &Target,
    catalog: &TsConfigCatalog,
    entries: &[(String, Option<&Export>, bool)],
) -> Extension {
    let mut result = Extension::default();
    let file = &target.abs_file;
    let mut background = background_source_root(file);
    if background.is_none()
        && !entries
            .iter()
            .any(|(_, item, _)| item.is_some_and(lifecycle))
    {
        return result;
    }
    // An extension can compile a client subpackage with its own package.json.
    // Only an enclosing host manifest pointing to this output consumes its hooks.
    for dir in file
        .ancestors()
        .skip(1)
        .take_while(|dir| dir.starts_with(&target.root))
    {
        let manifest = dir.join("package.json");
        if !target.visible_files().contains(&manifest) {
            continue;
        }
        // WXT belongs to the nearest package, even when an enclosing
        // VS Code extension also declares WXT.
        let is_background = background
            .take()
            .is_some_and(|root| root == dir || root == dir.join("src"));
        let Ok(package) = target.sources.parse_json_path(&manifest) else {
            result.unknown_host = true;
            result.unknown_background |= is_background;
            continue;
        };
        // WXT permits overrides of both source and entrypoint directories.
        // A conventional location is a possible consumer, never an importer.
        if is_background {
            result.wxt = ALL_DEPENDENCY_FIELDS
                .iter()
                .any(|field| package[*field]["wxt"].is_string());
        }
        if package["engines"]["vscode"].is_string() {
            let outputs = catalog.emitted_outputs(std::slice::from_ref(file));
            let implicit = catalog.implicit_entry_output(file, target.visible_files().iter());
            result.vscode = ["main", "browser"]
                .iter()
                .filter_map(|key| package[*key].as_str())
                .any(|path| {
                    let entry = normalize_path(&dir.join(path));
                    matches_entry(&entry, file)
                        || implicit
                            .as_ref()
                            .is_some_and(|output| matches_entry(&entry, output))
                        || outputs
                            .iter()
                            .any(|(_, output)| matches_entry(&entry, output))
                });
            if result.vscode {
                break;
            }
        }
    }
    result
}

fn matches_entry(entry: &Path, output: &Path) -> bool {
    let mut with_js = entry.as_os_str().to_owned();
    with_js.push(".js");
    entry == output || Path::new(&with_js) == output
}

// WXT matches background.[jt]s and background/index.[jt]s relative to entrypointsDir.
fn background_source_root(file: &Path) -> Option<&Path> {
    let parent = file.parent()?;
    let entries = match file.file_name()?.to_str()? {
        "background.ts" | "background.js" => parent,
        "index.ts" | "index.js" if parent.ends_with("background") => parent.parent()?,
        _ => return None,
    };
    entries
        .parent()
        .filter(|_| entries.ends_with("entrypoints"))
}
