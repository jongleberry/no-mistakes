def test_orders(db):
    assert db == "db"


def test_order_list(test_client):
    assert test_client.get("/orders").status_code == 200
