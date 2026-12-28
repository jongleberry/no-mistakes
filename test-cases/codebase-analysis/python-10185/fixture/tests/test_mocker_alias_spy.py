def test_price(mocker):
    p = mocker.spy
    p(subject(), "price")
