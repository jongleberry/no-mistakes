import httpx

client = httpx.Client()
client.get(f"http://localhost/users/{uid:03d}/edit?q={q}")
