from tests.facade import patch


def test_missing():
    patch("luma.gone.X")
