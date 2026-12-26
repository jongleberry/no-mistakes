from app.views import view


def test_worker():
    assert view() == "worker"
