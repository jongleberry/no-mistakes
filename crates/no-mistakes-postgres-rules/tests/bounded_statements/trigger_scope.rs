use super::fixture_root;
use no_mistakes_postgres_engine::{TriggerEvent, TriggerTiming};

#[test]
fn catalog_trigger_fanout_stays_outside_direct_target_row_bounds() {
    let root = fixture_root();
    let catalog = super::load_catalog(&root.join("trigger-direct-scope.json"));
    let trigger = &catalog.table("accounts").unwrap().triggers[0];
    assert_eq!(trigger.timing, TriggerTiming::After);
    assert_eq!(
        trigger.events,
        vec![TriggerEvent::Update, TriggerEvent::Delete]
    );
    assert!(trigger.for_each_row);
    assert_eq!(trigger.function, "fn_account_fanout");
    assert!(catalog.functions().any(|function| function
        .definition
        .contains("UPDATE orders SET account_id = NULL")));
}
