use super::HeldClassField;
use crate::extract::extract_held_client_tests::{covers_query, extract_held_client};

/// `pool` is a name of the constructor, `shared` one of the module. Only the second
/// means the same when the value is read at class scope.
#[test]
fn a_constructor_value_that_reads_a_local_name_is_not_followed() {
    for value in [
        "NAME",
        "NAME.main",
        "NAME['main']",
        "NAME.#own.main",
        "NAME()",
        "new NAME.Pool()",
        "await NAME",
        "(NAME || backup).main",
        "(backup ?? NAME).main",
        "(flag ? NAME : backup).main",
        "(flag ? backup : NAME).main",
        "(NAME as Pool).main",
    ] {
        let fields = |name: &str| {
            let value = value.replace("NAME", name);
            let source = format!(
                "class Repo {{ static #own; constructor({{ pool }}) {{ \
                 (async () => {{ this.db = {value}; }})(); }} }}"
            );
            extract_held_client(&source).class.fields
        };
        assert_eq!(fields("pool"), [], "{value}");
        let followed = fields("shared");
        assert_eq!(followed.len(), 1, "{value}");
        assert_eq!(followed[0].name, "db");
    }
}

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
            .filter_map(|call| Some(call.receiver.as_ref()?.name.as_str()))
            .collect();
        receivers.sort_unstable();
        assert_eq!(receivers, [field, field]);
        let declared: &HeldClassField = &facts.class.fields[0];
        assert_eq!(declared.name, field);
        assert_eq!(declared.type_name.as_deref(), Some("Pool"));
    }
}

/// A write counts from its own end to the end of its method, and a call of a method of
/// the class counts as the writes that the method makes, also through another method.
#[test]
fn a_write_counts_from_its_end_to_the_end_of_the_method() {
    let source = "class Repo { \
        set(next) { this.db = next; } \
        begin(next) { this.set(next); this.begin(next); } \
        run(next) { this.begin(next); this.count(); } \
        swap(next) { [this.db, this.old] = [next, this.db]; } \
        cast(next) { (this.db as any) = next; } \
        lazy() { this.db ??= make(); if (!this.db) this.db = make(); } \
        count() { return this.db; } }";
    let writes = extract_held_client(source).class.writes;
    let found: Vec<_> = writes
        .iter()
        .map(|write| {
            let (offset, until) = (write.offset as usize, write.until as usize);
            assert!(source[..until].ends_with('}'));
            let before = &source[..offset];
            let start = before.rfind(['{', ';']).map_or(0, |at| at + 1);
            (write.name.as_str(), before[start..].trim())
        })
        .collect();
    assert_eq!(
        found,
        [
            ("db", "this.db = next"),
            ("db", "this.set(next)"),
            ("db", "this.begin(next)"),
            ("db", "this.begin(next)"),
            ("db", "[this.db, this.old] = [next, this.db]"),
            ("old", "[this.db, this.old] = [next, this.db]"),
            ("db", "(this.db as any) = next"),
        ]
    );
}
