from acme_core.money import set_currency


def pytest_configure(config):
    set_currency("eur")
