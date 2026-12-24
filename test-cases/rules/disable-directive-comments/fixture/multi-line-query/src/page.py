"""Don't call this from a request."""

import psycopg

with psycopg.connect("db") as conn:
    conn.execute(  # no-mistakes-disable-line postgres-no-offset: small table
        """SELECT id FROM users
        ORDER BY id LIMIT 5 OFFSET 5"""
    )
