pub fn send_order(order: &Order) -> Result<Summary, &'static str> {
    let id = order.id;
    let amount = order.amount;
    if id == 0 || amount < 0 {
        return Err("Invalid payment");
    }
    Ok(Summary { id, amount })
}
