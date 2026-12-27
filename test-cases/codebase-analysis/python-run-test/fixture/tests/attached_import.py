import unittest

from app.method import runTest


class Smoke(unittest.TestCase):
    pass


Smoke.runTest = runTest
