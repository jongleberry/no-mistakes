from pytest import fixture


@fixture(name="pigment")
def swatch():
    return "violet"
