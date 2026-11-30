import psycopg.sql
import psycopg.sql as submodule

conn = psycopg.connect()
left, [right, *rest] = (1, [2, 3])
conn.execute("SELECT id FROM accounts LIMIT 10 OFFSET 1")
conn.execute((
    "SELECT id FROM accounts LIMIT 10 "
    "OFFSET 2"
))
conn.execute((
    ""
    """SELECT id FROM accounts
    LIMIT 10 OFFSET 3"""
))
conn, spare = other_connection(), None
conn.execute("SELECT id FROM accounts LIMIT 10 OFFSET 4")
submodule.connect().execute("SELECT id FROM accounts LIMIT 10 OFFSET 5")
