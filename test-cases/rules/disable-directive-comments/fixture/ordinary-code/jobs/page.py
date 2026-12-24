"""Don't call this from a request."""

import psycopg

with psycopg.connect("db") as conn:
    conn.execute("SELECT id FROM users ORDER BY id LIMIT 5 OFFSET 5"); half = 7 // 2  # no-mistakes-disable-line postgres-no-offset: small table
    conn.execute("SELECT id FROM users ORDER BY id LIMIT 5")  # no-mistakes-disable-line postgres-no-offset: no longer needed
