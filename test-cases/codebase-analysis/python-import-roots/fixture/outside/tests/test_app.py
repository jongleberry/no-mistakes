from app import create_app


def test_app():
    assert create_app() == "app"
