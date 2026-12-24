use super::HeldClassField;
use crate::extract::extract_held_client_tests::{covers_query, extract_held_client};

/// The rule needs a checkout, and both calls with their field, for `#pool` too.
#[test]
fn private_and_public_field_checkouts_and_queries_are_recorded() {
    for field in ["#pool", "pool"] {
        let source = format!(
            "class Repo {{ {field}: Pool; async run() {{ \
             const client = await this.{field}.connect(); \
             try {{ await this.{field}.query(); }} finally {{ client.release(); }} }} }}"
        );
        let facts = extract_held_client(&source);
        let query = format!("this.{field}.query");
        assert!(covers_query(&facts, &source, &query), "{field}");
        let mut receivers: Vec<_> = facts
            .class
            .calls
            .values()
            .filter_map(|call| call.receiver.as_deref())
            .collect();
        receivers.sort_unstable();
        assert_eq!(receivers, [field, field]);
        let declared: &HeldClassField = &facts.class.fields[0];
        assert_eq!(declared.name, field);
        assert_eq!(declared.type_name.as_deref(), Some("Pool"));
    }
}
