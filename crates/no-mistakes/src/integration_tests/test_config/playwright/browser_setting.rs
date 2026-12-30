pub(crate) use no_mistakes_playwright::playwright_config::BrowserSetting;

#[derive(Clone, Default)]
pub(super) struct Storage {
    pub(super) paths: std::collections::BTreeSet<String>,
    uncertain: bool,
    pub(super) unread_line: Option<u32>,
    // A spread of project options may omit use entirely. An explicit use
    // replaces the previous object, even if its contents are unknown.
    opaque_use: bool,
}

impl Storage {
    pub(super) fn set(&mut self, setting: BrowserSetting) {
        *self = Self::default();
        match setting {
            BrowserSetting::Override(Some(path)) => {
                self.paths.insert(path);
            }
            BrowserSetting::Unknown(_) | BrowserSetting::Override(None) => self.uncertain = true,
            BrowserSetting::Missing | BrowserSetting::Inherit => {}
        }
    }

    pub(super) fn obscure(&mut self, had_use: bool) {
        self.uncertain = true;
        self.opaque_use |= !had_use;
    }

    pub(super) fn merge(&mut self, mut next: Self) {
        if next.opaque_use {
            next.paths.append(&mut self.paths);
            next.unread_line = next.unread_line.or(self.unread_line);
        }
        *self = next;
    }

    pub(super) fn effective(&self, root: &Self) -> Option<(Vec<String>, bool)> {
        let mut paths = self.paths.clone();
        let inherit = self.uncertain || paths.is_empty();
        if inherit {
            paths.extend(root.paths.iter().cloned());
        }
        let certain = !(self.uncertain || inherit && root.uncertain);
        (!paths.is_empty()).then(|| (paths.into_iter().collect(), certain))
    }
}
