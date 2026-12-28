from helpers import browser

def test_request(i):
    browser.get(f"https://api.github.com/users/{i}/edit")
