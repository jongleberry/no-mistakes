pub(super) trait ValueNode: Sized {
    fn as_str(&self) -> Option<&str>;
    fn as_seq(&self) -> Option<&[Self]>;
    fn get_key(&self, key: &str) -> Option<&Self>;
    fn get_index(&self, index: usize) -> Option<&Self>;
}

impl ValueNode for serde_yaml::Value {
    fn as_str(&self) -> Option<&str> {
        self.as_str()
    }

    fn as_seq(&self) -> Option<&[Self]> {
        self.as_sequence().map(Vec::as_slice)
    }

    fn get_key(&self, key: &str) -> Option<&Self> {
        self.get(key)
    }

    fn get_index(&self, index: usize) -> Option<&Self> {
        self.as_sequence()?.get(index)
    }
}

impl ValueNode for serde_json::Value {
    fn as_str(&self) -> Option<&str> {
        self.as_str()
    }

    fn as_seq(&self) -> Option<&[Self]> {
        self.as_array().map(Vec::as_slice)
    }

    fn get_key(&self, key: &str) -> Option<&Self> {
        self.as_object()?.get(key)
    }

    fn get_index(&self, index: usize) -> Option<&Self> {
        self.as_array()?.get(index)
    }
}
