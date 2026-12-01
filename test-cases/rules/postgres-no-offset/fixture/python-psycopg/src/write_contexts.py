import psycopg

connection = psycopg.connect()
state = {}
state["count"] = 1
settings = Settings()
settings.enabled = True
connection: object
connection.execute("SELECT id FROM accounts LIMIT 10 OFFSET 1")
connection.execute = replacement
connection.execute("SELECT id FROM accounts LIMIT 10 OFFSET 2")

import psycopg
with psycopg.connect() as first:
    first.execute("SELECT id FROM accounts LIMIT 10 OFFSET 3")
    old = first
with psycopg.connect() as second:
    second.execute("SELECT id FROM accounts LIMIT 10 OFFSET 4")
old.execute("SELECT id FROM accounts LIMIT 10 OFFSET 5")
