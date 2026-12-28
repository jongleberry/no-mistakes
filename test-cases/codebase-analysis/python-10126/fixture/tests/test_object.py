import luma.rates


def test_rate(mocker):
    mocker.patch.object(luma.rates, "RATE")
