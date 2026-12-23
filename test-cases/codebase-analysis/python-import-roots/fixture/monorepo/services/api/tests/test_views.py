from app.views import view


def test_view():
    assert view() == "$1.00usd"
