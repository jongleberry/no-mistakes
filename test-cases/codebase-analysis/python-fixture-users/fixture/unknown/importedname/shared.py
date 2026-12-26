import pytest


@pytest.fixture
def vcr_config():
    return {"filter_headers": ["authorization"]}
