fn shipping_fee(express: bool) -> u32 {
    if express {
        15
    } else {
        5
    }
}
