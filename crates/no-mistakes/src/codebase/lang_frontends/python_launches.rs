// Keep process arguments in the same binding environment as file reads.
pub(super) enum Launch {
    Module(String),
    Script(PathBuf),
    UnknownModule,
}

impl Reads<'_, '_> {
    fn launch(&mut self, call: &ExprCall) -> Option<Launch> {
        let argv = call.arguments.find_argument_value("args", 0)?;
        let args = match argv {
            Expr::List(list) => list.elts.as_slice(),
            Expr::Tuple(tuple) => tuple.elts.as_slice(),
            _ => return None,
        };
        let [python, entry, rest @ ..] = args else {
            return None;
        };
        if !self.named(python, "sys.executable")
            || ![
                "subprocess.run",
                "subprocess.call",
                "subprocess.check_call",
                "subprocess.check_output",
                "subprocess.Popen",
            ]
            .iter()
            .any(|name| self.named(&call.func, name))
        {
            return None;
        }
        let Expr::StringLiteral(flag) = entry else {
            return self
                .path(entry)
                .map(|path| Launch::Script(normalize_path(&path)));
        };
        match flag.value.to_str() {
            "-m" => Some(match rest.first() {
                Some(Expr::StringLiteral(module)) if valid_module(module.value.to_str()) => {
                    Launch::Module(module.value.to_str().to_owned())
                }
                _ => Launch::UnknownModule,
            }),
            script if script.ends_with(".py") => Some(Launch::Script(script.into())),
            _ => None,
        }
    }
}

fn valid_module(name: &str) -> bool {
    name.split('.')
        .all(|part| !part.is_empty() && !part.contains(['/', '\\', '\0', ':']))
}

pub(super) fn link_launches(
    facts: &mut super::LangFactMap,
    bindings: &BTreeMap<PathBuf, super::Names>,
    packages: &[super::roots::Package],
    gaps: &mut Vec<(PathBuf, String)>,
) {
    for (source, scope) in bindings {
        if scope.launches.is_empty() {
            continue;
        }
        let mut targets = std::collections::BTreeSet::new();
        for launch in &scope.launches {
            match launch {
                Launch::UnknownModule => gaps.push((source.clone(),
                    "Cannot resolve Python -m target. Use a literal dotted module name or run the package tests.".into())),
                Launch::Script(path) => {
                    for package in packages {
                        let candidate = normalize_path(&package.dir.join(path));
                        if facts.files.contains_key(&candidate) {
                            targets.insert(candidate);
                        }
                    }
                }
                Launch::Module(name) => {
                    // A child may change cwd or PYTHONPATH. Keep every local
                    // match, including namespace packages with an entry point.
                    let main = format!("{name}.__main__");
                    for package in packages {
                        for import in [name, &main] {
                            for path in package.find(facts, import, true) {
                                targets.insert(path.clone());
                                targets.extend(super::package_initializers(path, import)
                                    .filter(|init| facts.files.contains_key(init)));
                            }
                        }
                    }
                }
            }
        }
        targets.remove(source);
        let file = facts
            .files
            .get_mut(source)
            .expect("indexed Python launcher");
        targets.extend(std::mem::take(&mut file.resolved_imports));
        file.resolved_imports = targets.into_iter().collect();
    }
}
