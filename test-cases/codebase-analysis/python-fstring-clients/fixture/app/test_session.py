import requests as http

def test_session(uid):
    with http.Session() as session:
        session.get(f"http://localhost:8000/users/{uid}/edit")
        session.get("/profiles/alice")
