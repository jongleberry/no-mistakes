mod imported {
    use serde_json::json;

    pub fn scored(ok: bool) -> serde_json::Value {
        json!({"value": if ok { 1 } else { 2 }})
    }
}

mod sibling {
    pub fn not_imported_here(ok: bool) -> serde_json::Value {
        json!({"value": if ok { 1 } else { 2 }})
    }
}

mod nested {
    use serde_json::json;

    mod child {
        pub fn not_inherited(ok: bool) -> serde_json::Value {
            json!({"value": if ok { 1 } else { 2 }})
        }
    }

    pub fn block_import(ok: bool) -> serde_json::Value {
        {
            json!({"value": if ok { 1 } else { 2 }})
        }
    }
}

mod conflicting {
    use serde_json::json;
    use tokio::select as json;

    pub fn ambiguous(ok: bool) -> serde_json::Value {
        json!({"value": if ok { 1 } else { 2 }})
    }
}
