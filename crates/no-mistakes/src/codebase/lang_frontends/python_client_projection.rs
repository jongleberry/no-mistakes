use super::super::super::LangFactMap;
use super::super::names::Modules;
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

struct Call {
    method: String,
    direct: bool,
    value: formats::Value,
    bases: Vec<Option<String>>,
    line: usize,
}

impl Reads<'_, '_> {
    pub(super) fn bind_class(
        &mut self,
        class: &ruff_python_ast::StmtClassDef,
        mut outer: BTreeMap<String, String>,
    ) {
        let name = format!("<class>{}", class.start().to_usize());
        let mut has_fields = false;
        for stmt in &class.body {
            let target = match stmt {
                Stmt::Assign(a) => a.targets.first(),
                Stmt::AnnAssign(a) => Some(a.target.as_ref()),
                _ => None,
            };
            if let Some(Expr::Name(field)) = target {
                if let Some(value) = self
                    .imports
                    .get(field.id.as_str())
                    .filter(|s| s.starts_with(formats::TEXT))
                {
                    has_fields = true;
                    outer.insert(format!("{name}.{}", field.id), value.clone());
                }
            }
        }
        if has_fields {
            for stmt in &class.body {
                if let Stmt::FunctionDef(method) = stmt {
                    self.clients
                        .classes
                        .insert(method.start().to_usize(), name.clone());
                }
            }
            outer.insert(class.name.to_string(), name);
        }
        self.imports = outer;
    }
}

impl Clients {
    pub(super) fn finish(&mut self, imports: BTreeMap<String, String>) {
        self.constants = imports
            .into_iter()
            .filter_map(|(key, value)| Some((key, value.strip_prefix(formats::TEXT)?.to_owned())))
            .collect();
    }

    pub(in super::super) fn with_lines(mut self, source: &str) -> Self {
        for call in &mut self.calls {
            call.line = memchr::memchr_iter(b'\n', &source.as_bytes()[..call.line]).count() + 1;
        }
        self
    }
}

pub(in super::super) fn project(
    facts: &mut LangFactMap,
    modules: &Modules,
    clients: BTreeMap<PathBuf, Clients>,
) -> BTreeSet<(PathBuf, usize)> {
    let mut gaps = BTreeSet::new();
    for (file, client) in &clients {
        let lookup = |name: &str| {
            let (module, field) = name.rsplit_once('.')?;
            let path = modules.get(file)?.get(module)?;
            clients.get(path)?.constants.get(field).cloned()
        };
        for call in &client.calls {
            for (raw, widen) in call.value.render(&client.values, &lookup) {
                for base in &call.bases {
                    if base.is_none() && !urls::looks_like_url(&raw) {
                        continue;
                    }
                    let base = base.as_deref();
                    let result = if widen {
                        urls::candidates(&raw, base)
                    } else {
                        local_path(&raw, base)
                    };
                    if let Ok(Some(path)) = &result {
                        facts
                            .python_mount_calls
                            .entry(file.clone())
                            .or_default()
                            .push((call.method.clone(), path.clone()));
                    }
                    if call.direct {
                        continue;
                    }
                    match result {
                        Ok(Some(path)) => {
                            facts
                                .python_clients
                                .entry(file.clone())
                                .or_default()
                                .push(path);
                            if urls::unknown_origin(&raw) {
                                gaps.insert((file.clone(), call.line));
                            }
                        }
                        Ok(None) => {}
                        Err(()) => {
                            gaps.insert((file.clone(), call.line));
                        }
                    }
                }
            }
        }
    }
    gaps
}
