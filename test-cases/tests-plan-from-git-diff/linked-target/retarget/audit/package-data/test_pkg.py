import pkgutil
def test_pkg(): assert pkgutil.get_data("alias", "price.txt")
