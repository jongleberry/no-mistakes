// A literal empty list can acquire owners later. An unreadable list cannot
// become complete just because a later addition is literal.
#[derive(PartialEq)]
enum AppList {
    Known(BTreeSet<String>),
    Unknown,
}

fn literal_apps(items: Option<&[Expr]>) -> AppList {
    let apps = items.and_then(|items| {
        items
            .iter()
            .map(|item| match item {
                Expr::StringLiteral(app) => Some(app.value.to_str().to_owned()),
                _ => None,
            })
            .collect()
    });
    apps.map_or(AppList::Unknown, AppList::Known)
}

impl Django {
    pub(super) fn record_apps(&mut self, value: &Expr) {
        let apps = literal_apps(app_items(value));
        self.apps = Some(if self.apps.as_ref().is_none_or(|prev| prev == &apps) {
            apps
        } else {
            AppList::Unknown
        });
    }

    pub(super) fn add_apps(&mut self, items: Option<&[Expr]>) {
        match (&mut self.apps, literal_apps(items)) {
            (Some(AppList::Known(apps)), AppList::Known(more)) => apps.extend(more),
            _ => self.apps = Some(AppList::Unknown),
        }
    }
}

pub(super) fn app_items(value: &Expr) -> Option<&[Expr]> {
    match value {
        Expr::List(list) => Some(&list.elts),
        Expr::Tuple(tuple) => Some(&tuple.elts),
        _ => None,
    }
}
