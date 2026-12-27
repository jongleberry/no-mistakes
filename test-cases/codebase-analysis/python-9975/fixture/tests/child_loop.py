from unittest import TestCase as Case
import rebound

for Case in [rebound.Base]:
    pass


class TestChild(Case):
    pass
