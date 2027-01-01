import pkg_alias
import pkg_nonexport


def exported():
    return pkg_alias.Cart().total()


def hidden():
    return pkg_nonexport.Cart().total()
