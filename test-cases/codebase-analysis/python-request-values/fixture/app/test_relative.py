import requests
from .constants import EDIT

def test_relative(u):
    requests.get(EDIT.format(u))
