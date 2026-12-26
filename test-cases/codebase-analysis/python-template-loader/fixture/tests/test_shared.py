from support.fixtures import shared


def test_shared(shared):
    assert shared.get_template("card.html").render().strip() == "shared"
