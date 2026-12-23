use super::types::RustUseBinding;

#[derive(Default)]
pub(super) struct ResolveState {
    active_uses: Vec<*const RustUseBinding>,
}

impl ResolveState {
    pub(super) fn enter_use(&mut self, binding: &RustUseBinding) -> bool {
        let key = std::ptr::from_ref(binding);
        if self.active_uses.contains(&key) {
            return false;
        }
        self.active_uses.push(key);
        true
    }

    pub(super) fn exit_use(&mut self, binding: &RustUseBinding) {
        let key = std::ptr::from_ref(binding);
        if let Some(index) = self.active_uses.iter().rposition(|active| *active == key) {
            self.active_uses.remove(index);
        }
    }
}
