from unittest import TestCase as Case


class TestSetup(Case):
    """A setup helper with ordinary class data."""
    count = 1
    enabled: bool = True

    def tearDown(self):
        pass
