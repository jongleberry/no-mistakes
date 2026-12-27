try:
    from rebound import Base as Case
except ImportError:
    from unittest import TestCase as Case


class TestChild(Case):
    pass
