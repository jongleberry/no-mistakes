from pytest import mark as m


class TestMethod:
    @m.usefixtures("db")
    def test_one(self):
        assert True
