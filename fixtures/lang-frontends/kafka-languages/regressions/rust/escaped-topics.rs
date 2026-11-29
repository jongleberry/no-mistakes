fn publish() {
    let _ = FutureRecord::<(), ()>::to("ord\u{65}rs");
    let _ = vec![FutureRecord::to("shipp\x65d")];
    let _ = BaseRecord::to(r#"raw.\x65"#);
    let _ = BaseRecord::to("ghost.\u{110000}");
    consumer.subscribe(&["orders"]);
}
