import psycopg

conn = psycopg.connect("")
conn.execute("SELECT id FROM orders WHERE id = 7")
conn.execute("SELECT id FROM orders WHERE id = %s", (order_id,))
conn.execute("SELECT id FROM orders WHERE id = %(id)s", {"id": order_id})
conn.execute("SELECT id FROM orders WHERE id > %s ORDER BY id LIMIT 5 OFFSET 5", (after,))
