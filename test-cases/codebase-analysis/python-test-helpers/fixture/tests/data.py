"""Data and settings with test-like names, and no test."""
import os

test_users = [{"id": 1}]
test_name: str = "user"
os.environ.setdefault("MODE", "test")


class Row(dict[str, int]):
    pass


if os.environ["MODE"] == "test":
    LIMIT = 1
