import pytest


@pytest.fixture
def celery_config(broker_url):
    return {"broker_url": broker_url}
