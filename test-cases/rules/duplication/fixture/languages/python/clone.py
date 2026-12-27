def total(prices, discount):
    amount = 0
    for price in prices:
        if price > discount:
            amount += price - discount
    return amount
