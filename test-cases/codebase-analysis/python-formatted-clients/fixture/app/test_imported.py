import requests
from constants import EDIT

def test_imported(uid):
    requests.get(EDIT.format(uid))
