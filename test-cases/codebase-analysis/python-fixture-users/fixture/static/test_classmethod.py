class TestCarts:
    @classmethod
    def test_name(db):
        assert db.__name__ == "TestCarts"
