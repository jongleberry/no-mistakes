import factory
from fastapi.testclient import TestClient

from shop.cart import make


class CartFactory(factory.Factory):
    items = [1]


class Response:
    client = TestClient


def make_cart():
    return make([1])
