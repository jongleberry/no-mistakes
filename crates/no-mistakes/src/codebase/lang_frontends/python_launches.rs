// Keep process arguments in the same binding environment as file reads.
pub(super) enum Launch {
    Module(String, PathBuf),
    Script(PathBuf, PathBuf),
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
                    .then(|| Launch::Script(script.into(), cwd.into()))
            }
            _ => self
                .path(entry)
                .map(|path| Launch::Script(normalize_path(&path), PathBuf::new())),
        }
    }
}

fn valid_module(name: &str) -> bool {
    name.split('.')
        .all(|part| !part.is_empty() && !part.contains(['/', '\\', '\0', ':']))
}

include!("python_launch_links.rs");
