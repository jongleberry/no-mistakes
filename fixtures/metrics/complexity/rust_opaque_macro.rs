fn opaque(candidate: Option<bool>) {
    let _matched = matches!(candidate, Some(flag) if flag);
}
