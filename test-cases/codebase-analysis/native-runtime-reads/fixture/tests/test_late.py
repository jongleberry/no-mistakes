def test_late():
    assert Path(__file__).with_name("late.txt").read_bytes()


from pathlib import Path
