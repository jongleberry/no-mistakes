use super::*;
use crate::codebase::ts_resolver::{normalize_path, ImportResolver, TsConfig};
use crate::codebase::ts_symbols::{FileSymbols, NamedImport};
use std::path::PathBuf;
use std::sync::Arc;

fn hoc_nested_fixture() -> PathBuf {
    normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/require-storybook-stories/fixture/hoc-nested"),
    )
}

fn menu_facts() -> CheckFileFacts {
    CheckFileFacts {
        symbols: Some(Arc::new(FileSymbols {
            imports: vec![
                NamedImport {
                    source: "./Card".to_string(),
                    imported: "Card".to_string(),
                    local: "Card".to_string(),
                    line: 1,
                    is_type_only: false,
                    is_require: false,
                },
                NamedImport {
                    source: "./Card".to_string(),
                    imported: "Columns".to_string(),
                    local: "Columns".to_string(),
                    line: 1,
                    is_type_only: false,
                    is_require: false,
                },
            ],
            ..Default::default()
        })),
        ..Default::default()
    }
}

fn lookup<'a>(
    root: &'a Path,
    shared: &'a CheckFactMap,
    resolver: &'a ImportResolver<'a>,
    index: &'a WrapperIndex,
) -> Lookup<'a> {
    Lookup {
        root,
        shared,
        resolver,
        index,
        resolved: FxHashMap::default(),
    }
}

fn wrapper_index() -> WrapperIndex {
    let card_key = "components/Card.tsx#Card".to_string();
    let mut components = FxHashSet::default();
    components.insert(card_key.clone());
    let mut component_or_wrapped_keys = FxHashSet::default();
    component_or_wrapped_keys.insert(card_key);
    WrapperIndex {
        functions: FxHashMap::default(),
        function_keys: FxHashSet::default(),
        components,
        wrapped: FxHashMap::default(),
        component_or_wrapped_keys,
    }
}

fn wrapped_export(name: &str, argument_call: ArgumentCall) -> WrappedExport {
    WrappedExport {
        name: name.to_string(),
        component: false,
        wrapper: "observer".to_string(),
        undeclared: None,
        calls: 1,
        component_argument: false,
        undeclared_arguments: Vec::new(),
        argument_calls: vec![argument_call],
    }
}

#[test]
fn argument_call_checks_imported_arguments_and_nested_calls() {
    let root = hoc_nested_fixture();
    let menu_path = root.join("components/Menu.tsx");
    let facts = menu_facts();
    let shared = CheckFactMap::default();
    let tsconfig = TsConfig {
        dir: root.clone(),
        paths: Vec::new(),
        paths_dir: root.clone(),
        base_url: None,
    };
    let resolver = ImportResolver::new(&tsconfig);
    let index = wrapper_index();
    let mut lookup = lookup(&root, &shared, &resolver, &index);

    let direct_component = ArgumentCall {
        undeclared: None,
        calls: 1,
        component_argument: false,
        undeclared_arguments: vec!["Card".to_string()],
        nested_calls: Vec::new(),
    };
    let non_component = ArgumentCall {
        undeclared: None,
        calls: 1,
        component_argument: false,
        undeclared_arguments: vec!["Columns".to_string()],
        nested_calls: Vec::new(),
    };
    let nested_component = ArgumentCall {
        undeclared: None,
        calls: 1,
        component_argument: false,
        undeclared_arguments: vec!["Columns".to_string()],
        nested_calls: vec![direct_component.clone()],
    };

    assert_eq!(
        lookup.resolve_export(
            "components/Menu.tsx#Direct".to_string(),
            &menu_path,
            &facts,
            &wrapped_export("Direct", direct_component),
            &mut FxHashSet::default(),
            &mut false,
        ),
        Some(Some("observer".to_string()))
    );
    assert_eq!(
        lookup.resolve_export(
            "components/Menu.tsx#Plain".to_string(),
            &menu_path,
            &facts,
            &wrapped_export("Plain", non_component),
            &mut FxHashSet::default(),
            &mut false,
        ),
        None
    );
    assert_eq!(
        lookup.resolve_export(
            "components/Menu.tsx#Nested".to_string(),
            &menu_path,
            &facts,
            &wrapped_export("Nested", nested_component),
            &mut FxHashSet::default(),
            &mut false,
        ),
        Some(Some("observer".to_string()))
    );
}
