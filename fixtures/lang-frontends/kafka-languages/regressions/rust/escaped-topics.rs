fn publish() {
    let _ = FutureRecord::<(), ()>::to("ord\u{65}rs");
    let _ = vec![FutureRecord::to("shipp\x65d")];
    let _ = BaseRecord::to(r#"raw.\x65"#);
    let _ = BaseRecord::to("ghost.\u{110000}");
    consumer.subscribe(&["orders"]);
}
fn associated_generics() {
    let _ = FutureRecord::to::<String>("generic.method");
    let _ = BaseRecord::<String, String>::to("generic.receiver");
    let _ = ::to("ghost.pathless");
}
