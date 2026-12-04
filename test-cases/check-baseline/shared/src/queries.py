import psycopg

connection = psycopg.connect("dbname=orders")
connection.execute(statement)
connection.execute("SELECT id FROM orders WHERE (")
connection.execute(load_import())  # no-mistakes-unanalyzable: The offline importer supplies this statement.
