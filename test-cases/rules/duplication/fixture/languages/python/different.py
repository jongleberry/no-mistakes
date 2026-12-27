"""Shared documentation
with enough repeated prose to exceed the thresholds
if it were considered part of the program.
This fragment is not an implementation.
"""
# Same imports, no copied code.
import sys
import re
from collections import Counter, ChainMap, namedtuple, deque, defaultdict
from pathlib import Path, PurePath, PosixPath, WindowsPath
from typing import Any, Iterator, Generic, Mapping, Sequence, Union, Callable

class Advisory:
    """Only a class docstring."""
    def amount(self):
        """A method docstring."""
        return self.value
