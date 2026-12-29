from psycopg import connect

cursor = connect().cursor()
cursor.execute("SELECT id FROM orders OFFSET 1 -- no-mistakes-disable-line postgres-no-offset")
# no-mistakes-disable-next-line postgres-no-offset
cursor.execute("SELECT id FROM orders OFFSET 1")
