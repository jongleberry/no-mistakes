impl Resolver {
    /// JS only lets `x.#name` reach a class that declares `#name`, but `x` may be
    /// a parameter or alias, so its write counts for every declaring class.
    fn collect_unknown_receiver_writes(
        &self,
        name: &str,
        writes: &mut Vec<super::collect::ClassFieldWrite>,
    ) {
        let mut receivers: Vec<u32> = self.data.class_ref_writes.keys().copied().collect();
        receivers.sort_unstable();
        let by_binding = receivers
            .into_iter()
            .filter(|&bid| !self.is_known_class_receiver(bid))
            .flat_map(|bid| &self.data.class_ref_writes[&bid])
            .filter_map(|(wname, private, w)| (*private && wname == name).then_some(w));
        let loose = self
            .data
            .loose_private_writes
            .iter()
            .filter_map(|(wname, w)| (wname == name).then_some(w));
        writes.extend(by_binding.chain(loose).cloned());
    }

    /// A class, or a `const` instance of one: its writes go to that class only.
    fn is_known_class_receiver(&self, bid: u32) -> bool {
        let is_instance = self.data.class_instances.get(&bid).is_some_and(|&(is_const, class)| {
            is_const && self.data.class_by_binding.contains_key(&class)
        });
        self.single_stable(bid) && (self.data.class_by_binding.contains_key(&bid) || is_instance)
    }
}
