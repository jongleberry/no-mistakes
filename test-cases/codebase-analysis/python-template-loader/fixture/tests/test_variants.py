import os
from pathlib import Path
import pytest
from jinja2 import Environment, FileSystemLoader

ROOT = Path(__file__).parent


if os.getenv("EARLY"):
    class Parent:
        def loader(self, directory):
            return FileSystemLoader(directory)
else:
    class Parent:
        def loader(self, directory):
            return None


class TestVariants(Parent):
    def test_variant(self):
        loader = self.loader(ROOT / "variants")
        if loader:
            assert Environment(loader=loader).get_template("card.html").render().strip() == "card"


@pytest.fixture(params=[ROOT / "fixture_params"])
def directory(request):
    return request.param


def test_fixture(directory):
    loader = FileSystemLoader(directory)
    assert Environment(loader=loader).get_template("card.html").render().strip() == "card"
