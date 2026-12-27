import json
from pathlib import Path

def test_data():
    assert json.loads((Path(__file__).parent / "data.json").read_text())
