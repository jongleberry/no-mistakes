fn publish() {
    let _ = FutureRecord::<(), ()>::to("ord\u{65}rs");
    let _ = vec![FutureRecord::to("shipp\x65d")];
    let _ = BaseRecord::to(r#"raw.\x65"#);
    let _ = BaseRecord::to("ghost.\u{110000}");
    consumer.subscribe(&["ord\u{65}rs", "ghost.\n", "\x5email.*"]);
}
fn raw_identifiers() {
    let _ = r#FutureRecord::r#to("raw.method");
    let _ = vec![r#BaseRecord::to("raw.macro")];
    let _ = r#MyFutureRecord::r#to("ghost.suffixed");
}
fn associated_generics() {
    let _ = FutureRecord::to::<String>("generic.method");
    let _ = BaseRecord::<String, String>::to("generic.receiver");
    let _ = ::to("ghost.pathless");
}
