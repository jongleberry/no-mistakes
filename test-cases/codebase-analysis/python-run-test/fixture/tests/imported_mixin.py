import unittest

from app.mixin import Runner


class Smoke(Runner, unittest.TestCase):
    pass
