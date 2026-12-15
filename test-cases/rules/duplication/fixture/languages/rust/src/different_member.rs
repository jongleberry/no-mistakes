pub fn audit_order(order: &Order) -> Result<Summary, &'static str> {
    let id = order.code;
    let amount = order.balance;
    if id == 0 || amount < 0 {
        return Err("Invalid payment");
    }
    Ok(Summary { code: id, balance: amount })
}
