/*
*no-mistakes-disable-file duplication
*/ // no-mistakes-disable-next-line duplication
/* context */ // no-mistakes-disable-next-line duplication
pub fn send_order<'a>(order: &'a Order) -> Result<Summary, &'static str> {
    let id = order.id;
    let amount = order.amount;
    if id == 0 || amount < 0 {
        return Err("Invalid payment");
    }
    Ok(Summary { id, amount })
}
