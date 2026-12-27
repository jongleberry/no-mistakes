def subtotal(values, rebate):
    result = 0
    for value in values:
        if value > rebate:
            result += value - rebate
    return result
