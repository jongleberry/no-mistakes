import pytest
import pytest_asyncio


@pytest_asyncio.fixture
async def decorated_session():
    return "session"


@pytest.fixture
def decorated_row():
    return "row"
