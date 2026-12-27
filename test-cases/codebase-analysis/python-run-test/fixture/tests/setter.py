import unittest

from app.method import runTest


class Smoke(unittest.TestCase):
    pass


setattr(Smoke, "runTest", runTest)
