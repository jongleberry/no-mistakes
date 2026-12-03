use super::resolve::schema_name_taken;
use crate::schema_state::SchemaState;

pub(super) fn allocate_schema_name(
    state: &SchemaState,
    schema: &str,
    first: &str,
    second: Option<&str>,
    label: &str,
) -> String {
    allocate_generated_name(first, second, label, |candidate| {
        schema_name_taken(state, schema, candidate)
    })
}

pub(super) fn allocate_generated_name(
    first: &str,
    second: Option<&str>,
    label: &str,
    mut taken: impl FnMut(&str) -> bool,
) -> String {
    std::iter::once(label.to_owned())
        .chain((1usize..).map(|suffix| format!("{label}{suffix}")))
        .map(|label| generated_name(first, second, &label))
        .find(|candidate| !taken(candidate))
        .expect("name suffixes are unbounded")
}

fn generated_name(first: &str, second: Option<&str>, label: &str) -> String {
    let extra = label.len() + 1 + usize::from(second.is_some());
    let limit = 63 - extra;
    let mut first_len = first.len();
    let mut second_len = second.map_or(0, str::len);
    while first_len + second_len > limit {
        if first_len > second_len {
            first_len -= 1;
        } else {
            second_len -= 1;
        }
    }
    let first = &first[..first.floor_char_boundary(first_len)];
    second.map_or_else(
        || format!("{first}_{label}"),
        |second| {
            format!(
                "{first}_{}_{label}",
                &second[..second.floor_char_boundary(second_len)]
            )
        },
    )
}
