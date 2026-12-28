def helper(mocker):
    mocker.patch("luma.rates.RATE")


def test_unrelated(monkeypatch, mocker):
    monkeypatch.patch("luma.rates.RATE")
    mocker.setattr("luma.rates.RATE", 0)
