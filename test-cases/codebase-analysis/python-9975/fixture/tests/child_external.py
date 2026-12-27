from external import Checks
from shop.client import Client
from unittest import TestCase


class Combined(Checks, Client, TestCase):
    pass
