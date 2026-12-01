#!/usr/bin/env rust-script
/// consumer.subscribe(&["ghost.doc_comment"]);
fn publish() {
    /* outer /* nested */ FutureRecord::to("ghost.comment"); */
    let r#type = FutureRecord::to(r"raw.rust");
    let _ = BaseRecord::to(r#"raw.rust.hash"#);
    let _ = rdkafka::producer::FutureRecord::<str, str>::to("raw.rust.generic");
    let _ = r#"FutureRecord::to("ghost.string")"#;
    let _ = vec![FutureRecord::to(r"raw.rust.macro")];
    let _ = select! { ready() => { BaseRecord::to(r#"raw.rust.select"#) } };
    let _ = vec!["FutureRecord::to(\"ghost.macro\")", "ignored"];
    let _ = r#"local "note" client.send("ghost.shared.rust")"#;
    let _ = r#"{"text":"it's fine","url":"https://example.com"}"#;
    consumer.subscribe(&["rust.after_raw_url"]);
    let _ = FutureRecord::to(r"ghost.
multiline");
    let _ = FutureRecord::to("");
    let _ = BaseRecord::to(b"ghost.bytes");
    let _ = FutureRecord::to('x');
    let _ = FutureRecord::to('\'');
    let _ = FutureRecord::to();
    let _ = FutureRecord::to(topic);
    let _ = FutureRecord::other("ghost.method");
    let _ = unrelated::<str>("ghost.function");
    let _ = vec![FutureRecord::to(), BaseRecord::to(b"ghost.macro_bytes")];
    let _ = vec![FutureRecord::to("ghost.expression".trim())];
}

macro_rules! publish_records {
    ($($payload:expr),*) => {
        $(let _ = FutureRecord::to("raw.rust.repetition").payload($payload);)*
    };
}

fn publish_macro() {
    publish_records!("body");
}
