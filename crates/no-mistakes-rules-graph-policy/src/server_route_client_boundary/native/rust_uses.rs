use syn::UseTree;

pub(super) fn scan_use_tree(
    tree: &UseTree,
    prefix: &mut Vec<String>,
    imports_reqwest_client: &mut bool,
    imports_server_router: &mut bool,
    client_evidence: &mut bool,
) {
    match tree {
        UseTree::Path(path) => {
            prefix.push(path.ident.to_string());
            scan_use_tree(
                &path.tree,
                prefix,
                imports_reqwest_client,
                imports_server_router,
                client_evidence,
            );
            prefix.pop();
        }
        UseTree::Group(group) => {
            for item in &group.items {
                scan_use_tree(
                    item,
                    prefix,
                    imports_reqwest_client,
                    imports_server_router,
                    client_evidence,
                );
            }
        }
        UseTree::Name(name) => {
            mark_use_root(
                prefix,
                Some(&name.ident.to_string()),
                imports_reqwest_client,
                imports_server_router,
            );
        }
        UseTree::Glob(_) => {
            mark_use_root(prefix, None, imports_reqwest_client, imports_server_router);
        }
        UseTree::Rename(rename) => {
            if prefix.first().is_some_and(|root| root == "reqwest") && rename.ident == "Client" {
                *client_evidence = true;
            }
            let leaf = if rename.ident == rename.rename {
                rename.ident.to_string()
            } else {
                String::new()
            };
            mark_use_root(
                prefix,
                Some(&leaf),
                imports_reqwest_client,
                imports_server_router,
            );
        }
    }
}

fn mark_use_root(
    prefix: &[String],
    leaf: Option<&str>,
    imports_reqwest_client: &mut bool,
    imports_server_router: &mut bool,
) {
    match prefix.first().map(String::as_str) {
        Some("reqwest") if leaf.is_none_or(|name| name == "Client") => {
            *imports_reqwest_client = true;
        }
        Some("axum" | "actix_web" | "rocket") => {
            *imports_server_router = true;
        }
        _ => {}
    }
}
