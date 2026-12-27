# ruff: noqa: F401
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
# RUFF: noqa: F401
import re  # noqa: F401 -- imported for side effects
import json  # noqa: E501 F401
import math  # noqa: F401-extra
import pathlib  # noqa: F401 explanation E501
import csv  # noqa: E501 -- F401
import enum  # imported for side effects  # noqa: F401
import abc  # type: ignore [arg-type,]  # noqa: F401
read()  # type: ignore[]
read()  # type: ignore[,,]
read()  # type: ignore[arg-type invalid]
import io  # a note about noqa: F401
import ast  # noqa: F401F403
import bisect  # noqa: F403F401-extra
# flake8: noqa
# flake8: noqa: F401
import pprint  # flake8: noqa
x = "hello"  # type: int  # type: ignore[assignment]
y = "hello"  # type: list[str]  # type: ignore
z = "hello"  # ordinary prose  # type: ignore[assignment]
w = "hello"  # type: some prose  # type: ignore
# ruff : noqa: F401
# flake8 : noqa: F401
# ruff : noqa
# RUFF : noqa: F401
