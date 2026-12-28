import unittest

class MyTests(unittest.TestCase):
    def test_a(self): self.skipTest("wrapped class")
MyTests = override_settings(DEBUG=True)(MyTests)

class Removed(unittest.TestCase):
    def test_removed(self): self.skipTest("removed")
Removed = None

class OptionalTests(unittest.TestCase):
    def test_one(self): self.skipTest("one")
if CI:
    OptionalTests = None

if CI:
    class ModelTests(unittest.TestCase):
        def test_forward(self): self.skipTest("both")
else:
    class ModelTests(unittest.TestCase): pass

try:
    class PlatformTests(unittest.TestCase):
        def test_os(self): self.skipTest("try")
except ImportError:
    class PlatformTests: pass

class CommonTests(unittest.TestCase):
    def test_base(self): self.skipTest("base")
class Concrete(CommonTests): pass
CommonTests = None

class Shared:
    def test_original(self): self.skipTest("original")
class Derived(Shared, unittest.TestCase): pass
class Shared:
    def test_wrong(self): self.skipTest("wrong")

class WrappedBase:
    def test_kept(self): self.skipTest("wrapped base")
WrappedBase = decorate(cls=WrappedBase)
class WrappedChild(WrappedBase, unittest.TestCase): pass
