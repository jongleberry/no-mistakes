from acme_core.money import fmt


def test_fmt():
    assert fmt(100) == "$1.00"
