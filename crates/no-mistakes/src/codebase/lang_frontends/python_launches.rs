// Keep process arguments in the same binding environment as file reads.
pub(super) enum Launch {
    Module(String, PathBuf),
    Script(PathBuf),
    UnknownModule,
}

impl Reads<'_, '_> {
    fn launch(&mut self, call: &ExprCall) -> Option<Launch> {
        let args = match call.arguments.find_argument_value("args", 0)? {
            Expr::List(list) => list.elts.as_slice(),
            Expr::Tuple(tuple) => tuple.elts.as_slice(),
            _ => return None,
        };
        let (python, mut rest) = args.split_first()?;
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
        let cwd = match call.arguments.find_keyword("cwd").map(|kw| &kw.value) {
            Some(Expr::StringLiteral(dir)) => PathBuf::from(dir.value.to_str()),
            _ => PathBuf::new(),
        };
        while let Some((entry, tail)) = rest.split_first() {
            rest = tail;
            let Expr::StringLiteral(arg) = entry else {
                return self.script(entry, &cwd);
            };
            let flag = arg.value.to_str();
            match flag {
                "--" => return self.script(rest.first()?, &cwd),
                "--check-hash-based-pycs" => rest = rest.get(1..)?,
                "-" => return None,
                _ if !flag.starts_with('-') => return self.script(entry, &cwd),
                _ => {
                    // CPython accepts clustered flags and attached operands.
                    for (index, option) in flag.char_indices().skip(1) {
                        match option {
                            'b' | 'B' | 'd' | 'E' | 'i' | 'I' | 'O' | 'P' | 'q' | 'R' | 's'
                            | 'S' | 'u' | 'v' | 'x' => {}
                            'W' | 'X' => {
                                if index + 1 == flag.len() {
                                    rest = rest.get(1..)?;
                                }
                                break;
                            }
                            'm' => {
                                let name = &flag[index + 1..];
                                let name = match (name, rest.first()) {
                                    ("", Some(Expr::StringLiteral(value))) => value.value.to_str(),
                                    _ => name,
                                };
                                return Some(if valid_module(name) {
                                    Launch::Module(name.to_owned(), cwd)
                                } else {
                                    Launch::UnknownModule
                                });
                            }
                            // -c consumes the program. Remaining args belong to it.
                            _ => return None,
                        }
                    }
                }
            }
        }
        None
    }

    fn script(&mut self, entry: &Expr, cwd: &Path) -> Option<Launch> {
        match entry {
            Expr::StringLiteral(arg) => {
                let script = arg.value.to_str();
                script
                    .ends_with(".py")
                    .then(|| Launch::Script(cwd.join(script)))
            }
            _ => self
                .path(entry)
                .map(|path| Launch::Script(normalize_path(&path))),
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
    let mut missing = BTreeMap::<PathBuf, Vec<(&PathBuf, &str)>>::new();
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
                Launch::Module(name, cwd) => {
                    // A child may change cwd or PYTHONPATH. Keep every local
                    // match, including namespace packages with an entry point.
                    let main = format!("{name}.__main__");
                    let mut found = false;
                    for package in packages {
                        let dir = normalize_path(&package.dir.join(cwd));
                        for import in [name, &main] {
                            let mut paths = package.find(facts, import, true);
                            if !cwd.as_os_str().is_empty() {
                                paths.extend(super::roots::locate(facts, &dir, import));
                            }
                            for path in paths {
                                found = true;
                                targets.insert(path.clone());
                                targets.extend(super::package_initializers(path, import)
                                    .filter(|init| facts.files.contains_key(init)));
                            }
                        }
                    }
                    if !found {
                        let base: PathBuf = name.split('.').collect();
                        for suffix in [base.with_extension("py"), base.join("__main__.py"), base.join("__init__.py")] {
                            missing.entry(suffix).or_default().push((source, name));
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
    // Check all unresolved names in one inventory pass. An unrelated
    // directory is evidence of a possible local launch, not an import root.
    if missing.is_empty() {
        return;
    }
    let mut local = std::collections::BTreeSet::new();
    for path in facts.files.keys() {
        for parent in path.ancestors().skip(1) {
            if let Some(matches) = missing.remove(path.strip_prefix(parent).unwrap()) {
                local.extend(matches);
            }
        }
    }
    for (source, name) in local {
        gaps.push((source.clone(), format!("Cannot resolve Python -m {name} from the configured roots. Set a literal cwd or run the package tests.")));
    }
}
