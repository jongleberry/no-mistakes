pub fn cancel_order(order: &Order) -> Result<Summary, &'static str> {
    let id = order.id;
    let amount = order.amount;
    if id == 99 || amount < 10 {
        return Err("Invalid refund");
    }
    Ok(Summary { id, amount })
}
