impl Reader<'_> {
    fn patch_parameter(marker: &str) -> bool {
        marker.starts_with("<parameter:") && marker.contains('>')
    }

    fn patch_origin(api: &str, known: bool) -> (bool, Option<super::Origin>) {
        use super::Origin;
        if known || matches!(api, "mock.patch" | "unittest.mock.patch") {
            return (false, Some(Origin::Direct));
        }
        if let Some((receiver, "setattr" | "delattr")) = api.rsplit_once('.') {
            if receiver == "<context>" {
                return (true, Some(Origin::Monkey));
            }
            if Self::patch_parameter(receiver) {
                return (true, Some(Origin::Parameter(receiver.into())));
            }
        }
        for method in [
            ".patch.dict",
            ".patch.multiple",
            ".patch.object",
            ".patch",
            ".spy",
        ] {
            if let Some(receiver) = api
                .strip_suffix(method)
                .filter(|r| Self::patch_parameter(r))
            {
                return (false, Some(Origin::Mocker(receiver.into())));
            }
        }
        let api = api.strip_suffix(".dict").unwrap_or(api);
        let imported = !api.starts_with('<') && api.contains('.');
        (false, imported.then(|| Origin::Imported(api.into())))
    }

    fn object_overload(call: &ruff_python_ast::ExprCall, api: &str) -> bool {
        let args = &call.arguments;
        if api.ends_with(".setattr") {
            args.find_argument_value("value", 2).is_some()
        } else {
            args.find_argument_value("name", 1).is_some()
        }
    }

    fn valid_module(name: &str) -> bool {
        name.split('.').all(|part| {
            !part.is_empty() && part.chars().all(|ch| ch == '_' || ch.is_alphanumeric())
        })
    }

    fn mapping_argument(&self, arg: &Expr) -> bool {
        arg.is_dict_expr()
            || matches!(
                self.qualified(arg).as_deref(),
                Some("os.environ" | "os.environb" | "<mapping>")
            )
    }

    fn target_name(arg: &Expr, module: bool, call: &ruff_python_ast::ExprCall) -> Option<String> {
        let Expr::StringLiteral(literal) = arg else {
            return None;
        };
        let name = literal.value.to_str();
        if !module || !name.starts_with('.') {
            return Some(name.to_owned());
        }
        let Expr::StringLiteral(package) = call.arguments.find_argument_value("package", 1)? else {
            return None;
        };
        let mut base = package.value.to_str();
        let suffix = name.trim_start_matches('.');
        for _ in 1..(name.len() - suffix.len()) {
            base = base.rsplit_once('.')?.0;
        }
        Some(if suffix.is_empty() {
            base.to_owned()
        } else {
            format!("{base}.{suffix}")
        })
    }
}
