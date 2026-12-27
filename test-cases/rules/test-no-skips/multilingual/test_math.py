import pytest

@pytest.mark.skip(reason="pending")
def test_first():
    value = compute()
    assert value == 42

def test_second():
    value = compute(
        # Same call despite the comment and line break.
    )
    assert value==42

def test_compound_first():
    for value in scores():
        assert value > 0

def test_compound_second():
    for value in scores():
          # The suite uses a different indentation width.
          assert value>0

def test_other_literal():
    for value in scores():
        assert value > 1
