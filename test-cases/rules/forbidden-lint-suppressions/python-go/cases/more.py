# ruff: noqa
# ruff: noqa: F401, E501
import os  # noqa
import sys  # NOQA: F401, F401, E501  # duplicate
def read():
    return "hello"  # type: ignore[return-value, arg-type]
value = read()  # type: ignore
another = read()  # type: ignore[unprotected]

text = """# noqa: F401
# type: ignore
"""
# example: # noqa: F401
# noquality
# type: ignored
# type: ignore[
# noqa:
# ruff: noqa: E501
example = 1  # ruff: noqa: F401
