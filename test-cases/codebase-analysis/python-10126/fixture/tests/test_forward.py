def replace(receiver):
    receiver.patch("luma.rates.RATE")


def forward(tool):
    replace(receiver=tool)


def test_forward(mocker):
    forward(mocker)
