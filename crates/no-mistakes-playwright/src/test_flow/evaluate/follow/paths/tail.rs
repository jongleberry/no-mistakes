use crate::test_flow::Statement;

// A direct return after an if belongs to every path only when neither
// arm can exit early. Keep nested control flow on the conservative path.
pub(super) fn common_tail(body: &[Statement]) -> (&[Statement], &[Statement]) {
    let Some((
        Statement::If {
            consequent,
            alternate,
            ..
        },
        tail,
    )) = body.split_first()
    else {
        return (body, &[]);
    };
    let linear = |stmt: &Statement| matches!(stmt, Statement::Bind(..) | Statement::Call(..));
    if consequent.iter().all(linear)
        && alternate.iter().flatten().all(linear)
        && matches!(tail.split_last(), Some((Statement::Return(..), prefix)) if prefix.iter().all(linear))
    {
        body.split_at(1)
    } else {
        (body, &[])
    }
}
