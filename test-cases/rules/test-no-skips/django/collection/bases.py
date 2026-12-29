from unittest import skip

class Imported:
    def test_short(self):
        value = 2
        assert value > 0


class Skipped:
    @skip("offline")
    def test_remote(self):
        assert False

    def test_variant(self):
        assert 9

    if enabled:
        def test_variant(self):
            assert 10
