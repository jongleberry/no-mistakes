from tests.data import test_users


def test_user_ids():
    assert test_users[0]["id"] == 1
