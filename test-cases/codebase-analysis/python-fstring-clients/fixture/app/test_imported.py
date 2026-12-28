from helpers import browser

def test_request(i):
    browser.get(f"/users/{i}/edit")
