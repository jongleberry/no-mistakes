use super::NavValue;

pub(in super::super) fn page_listener_callback(
    receiver: &NavValue<'_>,
    method: &str,
    args: &[NavValue<'_>],
) -> bool {
    use crate::test_flow::evaluate::handles::is_page_listener;
    use crate::test_flow::evaluate::helpers::HelperValue;
    let event = match args.first() {
        Some(NavValue::Text(text)) => Some(text.as_ref()),
        _ => None,
    };
    matches!(
        args.get(1),
        Some(NavValue::Callback(_) | NavValue::Closure(_))
    ) && is_page_listener(receiver.handle(), method, event)
}
