from acme_core.money import set_currency


def test_set_currency():
    assert set_currency("eur") == "EUR"
