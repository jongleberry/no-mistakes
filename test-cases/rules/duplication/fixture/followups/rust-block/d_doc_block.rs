/*/ divider */ /** no-mistakes-disable-file duplication: a doc comment is documentation, not a directive */
pub fn send_order<'a>(order: &'a Order) -> Result<Summary, &'static str> {
    let id = order.id;
    let amount = order.amount;
    if id == 0 || amount < 0 {
        return Err("Invalid payment");
    }
    Ok(Summary { id, amount })
}
