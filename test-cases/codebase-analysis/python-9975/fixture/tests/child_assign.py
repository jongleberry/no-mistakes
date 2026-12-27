from unittest import TestCase as Case
from tests import shared

Case = shared.Parent


class TestChild(Case):
    pass
