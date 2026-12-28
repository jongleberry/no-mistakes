from pathlib import Path

data = Path(__file__).with_name("data.json").read_text()
