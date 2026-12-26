from pathlib import Path
import pytest
from jinja2 import Environment, FileSystemLoader


@pytest.fixture
def shared():
    return Environment(loader=FileSystemLoader(Path(__file__).parent / "pages"))
