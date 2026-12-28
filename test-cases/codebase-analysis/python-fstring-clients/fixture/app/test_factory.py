from helpers import make

def test_request(i):
    browser = make()
    browser.get(f"/users/{i}/edit")
