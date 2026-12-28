import unittest

class Hooks(unittest.TestCase):
    def setUp(self): self.skipTest("wrapped")
    setUp = wrap(setUp)

    def tearDown(self): self.skipTest("removed")
    tearDown = None

class OptionalHooks(unittest.TestCase):
    def setUp(self): self.skipTest("one")
    if CI:
        setUp = other

    if CI:
        def tearDown(self): self.skipTest("both")
    else:
        def tearDown(self): pass

    try:
        def setUpClass(cls): cls.skipTest("try")
    except ImportError:
        def setUpClass(cls): pass
