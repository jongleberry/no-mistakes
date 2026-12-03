import psycopg

connection = psycopg.connect("dbname=orders")
connection.execute(statement)
