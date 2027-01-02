use super::{CheckFileFacts, ClientKind, ClientValues, Clients, FileIdMap};

pub(super) fn apply_clients(
    files: &mut FileIdMap<CheckFileFacts>,
    clients: Clients,
    values: &ClientValues,
) {
    for (path, line, import, expected) in clients {
        let Some(&value) = values.get(&(path.clone(), import)) else {
            continue;
        };

        let Some(boundary) = files
            .get_mut(&path)
            .and_then(|f| f.server_route_client_boundary.as_mut())
        else {
            continue;
        };
        match value {
            None | Some((ClientKind::Uncertain, _)) => boundary.unresolved_receivers.push((
                line,
                "cannot determine the imported receiver’s export".into(),
            )),
            Some(_) if expected == ClientKind::Uncertain => boundary.unresolved_receivers.push((
                line,
                "the receiver may have been replaced on another path".into(),
            )),
            Some((kind, _)) if kind != expected => continue,
            Some((_, false)) if expected == ClientKind::Factory => {
                boundary.unresolved_receivers.push((
                    line,
                    "cannot determine whether the factory returns an HTTP client".into(),
                ));
            }
            Some((_, false)) => boundary
                .unresolved_receivers
                .push((line, "only one branch exports an HTTP client".into())),
            Some((_, true)) => boundary.client_call_lines.push(line),
        }
    }
}
