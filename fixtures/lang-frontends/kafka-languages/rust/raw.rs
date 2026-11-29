fn publish() {
    /* outer /* nested */ FutureRecord::to("ghost.comment"); */
    let r#type = FutureRecord::to(r"raw.rust");
    let _ = BaseRecord::to(r#"raw.rust.hash"#);
    let _ = r#"FutureRecord::to("ghost.string")"#;
    let _ = FutureRecord::to(r"ghost.
multiline");
}
