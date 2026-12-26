def test_orders(db):
    db.append("order")
    assert db == ["order"]
