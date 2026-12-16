use crate::control_flow_shared::has_any;

pub(super) fn post_filter(text: &str) -> bool {
    has_any(
        text,
        &[
            ".Items?.filter(",
            ".Items.filter(",
            "items.filter(",
            "rows.filter(",
        ],
    )
}
