from helpers import make

def test_context(uid):
    with make() as browser:
        browser.get(f"/users/{uid}/edit")
