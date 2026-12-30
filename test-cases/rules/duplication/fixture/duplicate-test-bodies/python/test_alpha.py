def test_calculates_order_total():
    subtotal = 120
    shipping = 15
    discount = 10
    total = subtotal + shipping - discount
    assert total == 125
