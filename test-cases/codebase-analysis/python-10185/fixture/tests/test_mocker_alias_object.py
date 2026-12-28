def test_price(mocker):
    p = mocker.patch
    p.object(subject(), "price")
