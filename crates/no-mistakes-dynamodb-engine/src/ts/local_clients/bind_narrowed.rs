type NarrowedSlot = Option<(String, ClientSlot)>;

impl LocalClientIndex {
    pub(in crate::ts) fn synthetic_narrowed_slot(&self, key: &str) -> NarrowedSlot {
        if let Some(rest) = key.strip_prefix("\0map:") {
            return self.narrowed_map_slot(key, rest);
        }
        if let Some(rest) = key.strip_prefix("\0obj:") {
            return self.narrowed_object_slot(key, rest);
        }
        if let Some(rest) = key.strip_prefix("\0field:") {
            return self.narrowed_field_slot(key, rest);
        }
        self.narrowed_class_ref_slot(key.strip_prefix("\0cfield:")?)
    }

    fn narrowed_map_slot(&self, key: &str, rest: &str) -> NarrowedSlot {
        let (map_bid, _) = self.split_stable_key(rest)?;
        let Some(ResolvedBinding::Map { wrapper, promised }) = self.resolve_by_bid(map_bid) else {
            return None;
        };
        let slot = ClientSlot::client_with(wrapper.clone(), *promised);
        Some((key.to_owned(), slot))
    }

    fn narrowed_object_slot(&self, key: &str, rest: &str) -> NarrowedSlot {
        let (obj_bid, kr) = self.split_stable_key(rest)?;
        match self.resolve_by_bid(obj_bid)? {
            ResolvedBinding::Class(span) => {
                let name = kr.strip_prefix("lit:")?;
                self.defined_static_field(*span, name)
            }
            ResolvedBinding::Object(obj) => {
                let mut slot = eval_object_slot(obj, kr.strip_prefix("lit:"), false);
                slot.narrow_defined();
                (slot.state != ClientValue::Unrelated).then(|| (key.to_owned(), slot))
            }
            _ => None,
        }
    }

    fn narrowed_field_slot(&self, key: &str, rest: &str) -> NarrowedSlot {
        let mut parts = rest.splitn(3, ':');
        let span = parts.next()?.parse::<u32>().ok()?;
        let is_static = parts.next()? == "true";
        let mut slot = self.class_field_slot(span, is_static, parts.next()?)?;
        slot.narrow_defined();
        (slot.state != ClientValue::Unrelated).then(|| (key.to_owned(), slot))
    }

    fn narrowed_class_ref_slot(&self, rest: &str) -> NarrowedSlot {
        let (bid_s, name) = rest.split_once(':')?;
        let class_bid = bid_s.parse::<u32>().ok()?;
        let Some(ResolvedBinding::Class(span)) = self.resolve_by_bid(class_bid) else {
            return None;
        };
        self.defined_static_field(*span, name)
            .filter(|(_, slot)| slot.state != ClientValue::Unrelated)
    }

    /// Splits `<binding>:<key repr>`, keeping only keys that cannot change.
    fn split_stable_key<'k>(&self, rest: &'k str) -> Option<(u32, &'k str)> {
        let (bid_s, kr) = rest.split_once(':')?;
        let bid = bid_s.parse::<u32>().ok()?;
        self.is_stable_key_repr(kr).then_some((bid, kr))
    }

    fn defined_static_field(&self, span: u32, name: &str) -> NarrowedSlot {
        let mut slot = self.class_field_slot(span, true, name)?;
        slot.narrow_defined();
        Some((format!("\0field:{span}:true:{name}"), slot))
    }
}
