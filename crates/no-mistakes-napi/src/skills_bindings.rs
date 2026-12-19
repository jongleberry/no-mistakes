// `skill`: the agent skills bundled with the addon, listed or read by name. Included from lib.rs
// like the other binding groups.
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct SkillListOptions {}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct SkillGetOptions {
    name: String,
}

fn skill_report_json<T: serde::Serialize>(report: &T) -> napi::Result<String> {
    serde_json::to_string_pretty(report)
        .map_err(|error| napi::Error::from_reason(error.to_string()))
}

pub(crate) fn skill_list_json_impl(options: serde_json::Value) -> napi::Result<String> {
    options::parse_options_value::<SkillListOptions>(options)?;
    skill_report_json(&no_mistakes::skills::list_skills().map_err(options::to_napi_error)?)
}

pub(crate) fn skill_get_json_impl(options: serde_json::Value) -> napi::Result<String> {
    let options = options::parse_options_value::<SkillGetOptions>(options)?;
    skill_report_json(
        &no_mistakes::skills::skill_document(&options.name).map_err(options::to_napi_error)?,
    )
}

json_binding!(
    list_skills_json,
    "listSkillsJson",
    skill_list_json_impl,
    pure
);
json_binding!(get_skill_json, "getSkillJson", skill_get_json_impl, pure);

#[cfg(test)]
mod skills_tests;
