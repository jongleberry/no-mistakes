import psycopg

conn = psycopg.connect()
count = 0
count += 1
conn.execute("SELECT id FROM accounts OFFSET 1")
cache = {"key": count}
del cache["key"]
conn.execute("SELECT id FROM accounts OFFSET 2")
assert count > 0
conn.execute("SELECT id FROM accounts OFFSET 3")
del count, cache
conn.execute("SELECT id FROM accounts OFFSET 4")
del conn
conn.execute("SELECT id FROM accounts OFFSET 5")

conn = psycopg.connect()
conn += unknown
conn.execute("SELECT id FROM accounts OFFSET 6")

conn = psycopg.connect()
conn.execute += replacement
conn.execute("SELECT id FROM accounts OFFSET 7")

import psycopg

conn = psycopg.connect()
assert (conn := unknown)
conn.execute("SELECT id FROM accounts OFFSET 8")
