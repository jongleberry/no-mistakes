import httpx

client = httpx.Client()
client.get(f"{base}/users/{uid:03d}/edit?q={q}")
