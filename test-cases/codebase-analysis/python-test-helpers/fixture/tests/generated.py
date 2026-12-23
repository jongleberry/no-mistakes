from tests.factories import make_cart


def case():
    def run():
        assert make_cart()

    return run


test_generated = case()
