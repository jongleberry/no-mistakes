"""Shared fixtures, with the ordinary module code that surrounds them."""

from __future__ import annotations

import logging
import os
from contextlib import contextmanager
from pathlib import Path
from typing import TYPE_CHECKING

import pytest

if TYPE_CHECKING:
    from collections.abc import Iterator

try:
    import ujson as json
except ImportError:
    json = None

ROOT = Path(__file__).parent
TOKEN = os.environ.get("TOKEN", "none")
TABLES = ["orders", "users"]
TIMEOUT: int = 5
RETRIES: int
log = logging.getLogger(__name__)


class FakeClient:
    def get(self, url):
        return url


@contextmanager
def opened(name):
    yield name


@pytest.fixture
def db() -> Iterator[str]:
    with opened("db") as name:
        yield name


@pytest.fixture(autouse=False)
def seed():
    return 7
