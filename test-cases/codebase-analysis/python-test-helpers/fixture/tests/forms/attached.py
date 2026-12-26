import sys

from tests.generated import case

setattr(sys.modules[__name__], "test_attached", case())
