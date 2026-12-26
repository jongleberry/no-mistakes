import logging

from config import settings


def test_currency():
    logging.info("currency")
    assert settings["currency"] == "EUR"
