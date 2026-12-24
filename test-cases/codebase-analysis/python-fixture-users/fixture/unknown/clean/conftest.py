import pytest
import pytest_asyncio
from pytest_mock import MockerFixture


@pytest.fixture
def clean_row():
    return "row"
