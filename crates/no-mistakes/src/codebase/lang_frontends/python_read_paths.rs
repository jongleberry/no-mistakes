impl Reads<'_, '_> {
    // Deleting a module name can expose a builtin again. In a function
    // the declared local stays local even after its value is deleted.
    fn delete(&mut self, name: &str) {
        if !self.function_scope && name == "open" {
            self.imports.remove(name);
        } else {
            self.hide(name);
        }
    }

    fn hide(&mut self, name: &str) {
        if name == "open" || name == "__file__" {
            self.imports.insert(name.into(), String::new());
        } else {
            self.imports.remove(name);
        }
    }

    fn named(&self, expr: &Expr, target: &str) -> bool {
        match expr {
            Expr::Name(n) => self
                .imports
                .get(n.id.as_str())
                .is_some_and(|name| name == target),
            Expr::Attribute(a) => target.rsplit_once('.').is_some_and(|(base, field)| {
                a.attr.as_str() == field && self.named(&a.value, base)
            }),
            _ => false,
        }
    }

    fn read_or_launch(&mut self, call: &ExprCall) {
        let start = self.links.len();
        if self.named(&call.func, "pkgutil.get_data") {
            let args = &call.arguments;
            if let (Some(Expr::StringLiteral(package)), Some(Expr::StringLiteral(resource))) = (
                args.find_argument_value("package", 0),
                args.find_argument_value("resource", 1),
            ) {
                let package: PathBuf = package.value.to_str().split('.').collect();
                self.package_data
                    .push(package.join(resource.value.to_str()));
            }
        } else if let Some(launch) = self.launch(call) {
            self.launches.push(launch);
        } else if let Some(path) = self.read(call) {
            self.files.push(normalize_path(&path));
        } else {
            // Discard partial paths when an operand was dynamic.
            self.links.truncate(start);
        }
    }

    fn read(&mut self, call: &ExprCall) -> Option<PathBuf> {
        let args = &call.arguments;
        if matches!(call.func.as_ref(), Expr::Name(n) if n.id.as_str() == "open" && !self.imports.contains_key("open"))
        {
            if let Some(mode) = args.find_argument_value("mode", 1) {
                let Expr::StringLiteral(mode) = mode else {
                    return None;
                };
                let mode = mode.value.to_str();
                if !mode.contains(['r', '+']) {
                    return None;
                }
            }
            return self.path(args.find_argument_value("file", 0)?);
        }
        let Expr::Attribute(method) = call.func.as_ref() else {
            return None;
        };
        matches!(method.attr.as_str(), "read_text" | "read_bytes")
            .then(|| self.path(&method.value))?
    }

    fn path(&mut self, expr: &Expr) -> Option<PathBuf> {
        match expr {
            Expr::Attribute(a) if a.attr.as_str() == "parent" => {
                self.path(&a.value)?.parent().map(Path::to_owned)
            }
            Expr::BinOp(op) if op.op == Operator::Div => join(self.path(&op.left)?, &op.right),
            Expr::Call(call) => {
                let args = call.arguments.args.as_ref();
                if let Expr::Attribute(a) = call.func.as_ref() {
                    if a.attr.as_str() == "resolve" {
                        let path = normalize_path(&self.path(&a.value)?);
                        // A following parent or with_name must see the target
                        // directory. Keep ordinary paths on the inventory fast path.
                        if self
                            .inventory
                            .classification_for_path(&path)
                            .is_some_and(|kind| kind.is_lexical_symlink())
                        {
                            let target = std::fs::canonicalize(&path).ok()?;
                            self.links.push(path);
                            return Some(target);
                        }
                        return Some(path);
                    }
                    if a.attr.as_str() == "with_name" {
                        let [Expr::StringLiteral(name)] = args else {
                            return None;
                        };
                        let name = Path::new(name.value.to_str());
                        if name.file_name() == Some(name.as_os_str()) {
                            return Some(self.path(&a.value)?.with_file_name(name));
                        }
                    }
                    if a.attr.as_str() == "joinpath" {
                        return args.iter().try_fold(self.path(&a.value)?, join);
                    }
                }
                let (first, rest) = args.split_first()?;
                if self.named(&call.func, "os.path.join") {
                    return rest.iter().try_fold(self.path(first)?, join);
                }
                if matches!(first, Expr::Name(n) if n.id.as_str() == "__file__" && !self.imports.contains_key("__file__"))
                    && rest.is_empty()
                {
                    if self.named(&call.func, "pathlib.Path") {
                        return Some(self.file.to_owned());
                    }
                    if self.named(&call.func, "os.path.dirname") {
                        return self.file.parent().map(Path::to_owned);
                    }
                }
                None
            }
            _ => None,
        }
    }
}

fn join(base: PathBuf, expr: &Expr) -> Option<PathBuf> {
    let Expr::StringLiteral(s) = expr else {
        return None;
    };
    let part = Path::new(s.value.to_str());
    part.is_relative().then(|| base.join(part))
}
