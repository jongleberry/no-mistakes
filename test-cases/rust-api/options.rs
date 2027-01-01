use no_mistakes::config::v2::schema::RuleDef;

fn main() {
    let rule: RuleDef = serde_yaml::from_str(include_str!("rule.yml")).unwrap();
    println!("{}", std::any::type_name_of_val(&rule.options));
    println!("{}", rule.try_rule_options::<serde_json::Value>().unwrap());
}
