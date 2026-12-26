import pytest

from plugins.ledger import entries


@pytest.fixture(autouse=True)
def plugin_ledger():
    return entries()
