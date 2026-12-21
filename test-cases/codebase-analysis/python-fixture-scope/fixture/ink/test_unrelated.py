def describe(pigment):
    return pigment


def test_default(pigment="green"):
    assert describe(pigment) == "green"
