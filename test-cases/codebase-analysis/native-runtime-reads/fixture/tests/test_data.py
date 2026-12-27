import json
from pathlib import Path

def test_data():
    assert [Path for Path in ()] == []
    assert json.loads((Path(__file__).parent / "data.json").read_text())
