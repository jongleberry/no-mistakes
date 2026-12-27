"""Client utilities."""
import logging
from . import client

VERSION = 1


class Options:
    pass


def logger():
    return logging.getLogger(__name__)
