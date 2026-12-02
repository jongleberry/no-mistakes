fn check_pair(left: Option<bool>, right: Option<bool>) -> (bool, bool) {
    (matches!(left, Some(flag) if flag), matches!(right, Some(flag) if flag))
}
