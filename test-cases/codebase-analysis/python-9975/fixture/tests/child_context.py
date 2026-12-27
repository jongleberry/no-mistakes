from contextlib import nullcontext
from unittest import TestCase as Case
import rebound

with nullcontext(rebound.Base) as Case:
    pass


class Child(Case):
    pass
