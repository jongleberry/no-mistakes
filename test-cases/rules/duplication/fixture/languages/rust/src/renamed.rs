pub fn refund_order(refund: &Refund) -> Result<Receipt, &'static str> {
    let key = refund.id;
    let total = refund.amount;
    if key == 0 || total < 0 {
        return Err("Invalid payment");
    }
    Ok(Receipt { id: key, amount: total })
}
