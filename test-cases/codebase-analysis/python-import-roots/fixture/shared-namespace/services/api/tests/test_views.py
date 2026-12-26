from acme.api.views import view


def test_view():
    assert view() == "100"
