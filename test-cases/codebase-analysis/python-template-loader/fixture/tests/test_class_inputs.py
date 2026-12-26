import os
from pathlib import Path
import pytest
from jinja2 import Environment, FileSystemLoader

ROOT = Path(__file__).parent


@pytest.fixture
def base_dir():
    return ROOT / "unused"


@pytest.fixture
def pages(base_dir):
    return base_dir / "pages"


if os.getenv("EARLY"):
    class Base:
        directory = ROOT / "inherited_a"
else:
    class Base:
        directory = ROOT / "inherited_b"


class TestInputs(Base):
    @pytest.fixture
    def base_dir(self):
        return ROOT / "override"

    def make_loader(self, directory):
        return FileSystemLoader(directory)

    def test_method(self):
        loader = self.make_loader(ROOT / "method")
        assert Environment(loader=loader).get_template("card.html").render().strip() == "card"

    def test_override(self, pages):
        loader = FileSystemLoader(pages)
        assert Environment(loader=loader).get_template("card.html").render().strip() == "card"

    def test_conditional_base(self):
        loader = FileSystemLoader(self.directory)
        assert Environment(loader=loader).get_template("card.html").render().strip() == "card"
