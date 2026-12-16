use crate::control_flow_shared::has_any;

pub(super) fn post_filter(text: &str) -> bool {
    has_any(
        text,
        &[
            ".items().iter().filter(",
            ".items.into_iter().filter(",
            ".items().into_iter().filter(",
            "items.iter().filter(",
            "items.into_iter().filter(",
        ],
    )
}
