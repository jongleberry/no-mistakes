from routers.users import list_users


def test_users():
    assert list_users() == ["ada"]
