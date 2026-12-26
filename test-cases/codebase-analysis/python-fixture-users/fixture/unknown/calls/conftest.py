import pytest

from calls.app import create_app

app = create_app()


@pytest.fixture
def calls_row():
    return app
