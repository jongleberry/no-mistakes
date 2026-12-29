use serde_json::Value;
use std::collections::BTreeSet;

impl super::PackageManifestAnalysis {
    pub(super) fn parse_manifests(
        &mut self,
        file: &str,
        before: &str,
        after: &str,
        workspace: bool,
    ) -> (Value, Value) {
        let before = parse(before, workspace);
        let after = parse(after, workspace);
        if test_script_changed(&before, &after) {
            self.changed_test_scripts.insert(file.to_owned());
        }
        (before, after)
    }
}

fn parse(text: &str, workspace: bool) -> Value {
    // Directory resolution accepts a BOM. Workspace validation is stricter.
    let text = if workspace {
        text
    } else {
        text.strip_prefix('\u{FEFF}').unwrap_or(text)
    };
    serde_json::from_str(text).unwrap_or(Value::Null)
}

fn test_script_changed(before: &Value, after: &Value) -> bool {
    fn script(manifest: &Value) -> Option<&str> {
        manifest.get("scripts")?.get("test")?.as_str()
    }
    before.is_object() && after.is_object() && script(before) != script(after)
}

const DEPENDENCY_FIELDS: [&str; 4] = [
    "dependencies",
    "devDependencies",
    "optionalDependencies",
    "peerDependencies",
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum PackageManifestChange {
    DependencyOnly(BTreeSet<String>),
    FormattingOnly,
    Resolution {
        previous_name: Option<String>,
        main_only: bool,
    },
    Broad,
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
pub(super) fn classify_change(before: &str, after: &str) -> Result<PackageManifestChange, ()> {
    classify_parsed(parse(before, true), parse(after, true))
}

pub(super) fn classify_parsed(before: Value, after: Value) -> Result<PackageManifestChange, ()> {
    let (Value::Object(mut before), Value::Object(mut after)) = (before, after) else {
        return Err(());
    };
    for manifest in [&before, &after] {
        if DEPENDENCY_FIELDS.iter().any(|field| {
            manifest.get(*field).is_some_and(|dependencies| {
                dependencies.as_object().is_none_or(|dependencies| {
                    dependencies.values().any(|value| !value.is_string())
                })
            })
        }) {
            return Err(());
        }
    }
    if before == after {
        return Ok(PackageManifestChange::FormattingOnly);
    }
    if before.get("name") != after.get("name") {
        let previous_name = before
            .get("name")
            .and_then(serde_json::Value::as_str)
            .map(str::to_owned);
        return Ok(PackageManifestChange::Resolution {
            previous_name,
            main_only: false,
        });
    }
    if [
        "exports",
        "imports",
        "main",
        "module",
        "types",
        "workspaces",
    ]
    .iter()
    .any(|key| before.get(*key) != after.get(*key))
    {
        return Ok(PackageManifestChange::Resolution {
            previous_name: None,
            main_only: {
                before.remove("main");
                after.remove("main");
                before == after
            },
        });
    }
    let mut changed_packages = BTreeSet::new();
    for field in DEPENDENCY_FIELDS {
        let before_dependencies = before.get(field).and_then(serde_json::Value::as_object);
        let after_dependencies = after.get(field).and_then(serde_json::Value::as_object);
        let names = before_dependencies
            .into_iter()
            .flat_map(|dependencies| dependencies.keys())
            .chain(
                after_dependencies
                    .into_iter()
                    .flat_map(|dependencies| dependencies.keys()),
            );
        for name in names {
            if before_dependencies.and_then(|dependencies| dependencies.get(name))
                != after_dependencies.and_then(|dependencies| dependencies.get(name))
            {
                changed_packages.insert(name.clone());
            }
        }
    }
    for field in DEPENDENCY_FIELDS {
        before.remove(field);
        after.remove(field);
    }
    Ok(if !changed_packages.is_empty() && before == after {
        PackageManifestChange::DependencyOnly(changed_packages)
    } else {
        PackageManifestChange::Broad
    })
}

/// An unbuilt export can still fall back to main. Only exclude named consumers
/// when the selected export is available at both compared revisions.
pub(super) fn uses_root_export(
    package: &crate::codebase::workspaces::WorkspacePackage,
    revisions: &super::RevisionSources,
) -> bool {
    use crate::codebase::ts_resolver::normalize_path;
    use crate::codebase::workspace_resolution::exports_to_entry_path;

    package
        .exports
        .as_ref()
        .and_then(exports_to_entry_path)
        .is_some_and(|target| {
            let export = normalize_path(&package.dir.join(target));
            package.entry.as_ref() == Some(&export)
                && revisions.read_base(&export).is_some()
                && revisions.read_after(&export).is_some()
        })
}
