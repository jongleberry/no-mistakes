import pkg_modalias


def use():
    return pkg_modalias.models.Cart().total()


if __name__ == "__main__":
    print("module alias re-export:", use())
