// A joined receiver can have several origins or path prefixes. Keep the
// original bindings so an alias or another join can reuse the same evidence.
const HELPER: &str = "<helper>";
const GROUP: &str = "<client bases>";

pub(super) fn possible_receiver(binding: &str) -> bool {
    binding == HELPER || may_be_client(binding)
}

// An opaque helper can also produce a URL. Only a known receiver
// takes precedence over URL alternatives in the same binding.
fn may_be_client(binding: &str) -> bool {
    binding.starts_with(CLIENT)
        || binding.starts_with(GROUP)
        || matches!(binding, "requests" | "httpx")
}

impl Clients {
    fn group(&self, binding: &str) -> Option<&BTreeSet<String>> {
        let index = binding.strip_prefix(GROUP)?.parse::<usize>().ok()?;
        self.groups.get(index)
    }

    pub(super) fn merge_receiver(
        &mut self,
        bindings: &mut BTreeMap<String, String>,
        key: String,
        value: String,
    ) {
        let joined = match bindings.get(&key) {
            Some(old) if old != &value && possible_receiver(old) => self.join_receiver(old, &value),
            _ => value,
        };
        bindings.insert(key, joined);
    }

    fn join_receiver(&mut self, left: &str, right: &str) -> String {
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
    possible_receiver(value) || formats::is_value(value)
}
