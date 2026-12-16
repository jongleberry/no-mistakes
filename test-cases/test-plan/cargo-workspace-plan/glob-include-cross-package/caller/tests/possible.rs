mod helper;

enum Switch {
    On,
}

use Switch::*;

#[test]
fn possible() {
    let _ = On;
    let name = if std::env::var("POSSIBLE_FIXTURE").is_ok() {
        "data.txt"
    } else {
        "possible-only.txt"
    };
    let _ = std::fs::read_to_string(
        std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../owner/fixtures")
            .join(name),
    );
}

#[test]
fn confirmed() {
    assert!(!helper::load().is_empty());
}
