from psycopg import connect

conn = connect()
(lambda: conn.execute("SELECT id FROM accounts LIMIT 10 OFFSET 1"))()
[row for row in entries if conn.execute("SELECT id FROM accounts LIMIT 10 OFFSET 2")]
[row for row in entries if (conn := other_connection())]
conn.execute("SELECT id FROM accounts LIMIT 10 OFFSET 3")
from psycopg import connect
conn = connect()
conn.execute(query="SELECT id FROM accounts LIMIT 10 OFFSET 4", params=())
from helpers import *
conn.execute("SELECT id FROM accounts LIMIT 10 OFFSET 5")
