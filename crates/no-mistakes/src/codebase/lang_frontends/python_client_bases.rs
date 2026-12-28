// A joined receiver can have several origins or path prefixes. Keep the
// original bindings so an alias or another join can reuse the same evidence.
const GROUP: &str = "<client bases>";

pub(super) fn may_be_client(binding: &str) -> bool {
    binding.starts_with(CLIENT)
        || binding.starts_with(GROUP)
        || matches!(binding, "requests" | "httpx")
}

impl Clients {
    fn group(&self, binding: &str) -> Option<&BTreeSet<String>> {
        let index = binding.strip_prefix(GROUP)?.parse::<usize>().ok()?;
        self.groups.get(index)
    }

    pub(super) fn join_receiver(&mut self, left: &str, right: &str) -> String {
        let mut receivers = BTreeSet::new();
        for arm in [left, right] {
            if let Some(group) = self.group(arm) {
                receivers.extend(group.iter().cloned());
            } else {
                receivers.insert(arm.to_owned());
            }
        }
        for arm in [left, right] {
            if self.group(arm) == Some(&receivers) {
                return arm.to_owned();
            }
        }
        let index = self.groups.len();
        self.groups.push(receivers);
        format!("{GROUP}{index}")
    }
}

pub(super) fn request_binding(value: &str) -> bool {
    may_be_client(value) || formats::is_value(value)
}
