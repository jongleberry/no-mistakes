def test_rate(mocker):
    mocker.patch.multiple("luma.rates", RATE=5)
