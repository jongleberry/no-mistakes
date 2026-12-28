from tests.facade import patch


def test_cache():
    patch.dict("luma.rates.CACHE", {})
