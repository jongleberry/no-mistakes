import psycopg

connection = psycopg.connect("dbname=orders")
connection.execute(
    statement,
    (first, second),
)
connection.execute(render((statement)))
connection.execute(f"SELECT * FROM {new_table}")
