mod billing {
    fn invoice(values: &[i32]) -> i32 {
        let mut total = 0;
        for value in values {
            if *value > 0 {
                total += value * 2;
            }
        }
        total + 5
    }

    fn refund(values: &[i32]) -> i32 {
        let mut total = 0;
        for value in values {
            if *value > 0 {
                total += value * 2;
            }
        }
        total + 5
    }

    fn count(values: &[i32]) -> i32 {
        values.len() as i32
    }
}
