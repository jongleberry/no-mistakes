import psycopg

connection = psycopg.connect("dbname=orders")
connection.execute("SELECT id FROM orders OFFSET 3")
