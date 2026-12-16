pub fn send_order<'a>(order: &'a Order) -> Result<Summary, &'static str> { /* signature */ // no-mistakes-disable-line duplication
    let id = order.id;
    let amount = order.amount;
    if id == 0 || amount < 0 {
        return Err("Invalid payment");
    }
    Ok(Summary { id, amount })
}
