import pkg
from pkg import Cart


def package_direct():
    print(Cart().total())


def package_attribute():
    print(pkg.Cart().total())
