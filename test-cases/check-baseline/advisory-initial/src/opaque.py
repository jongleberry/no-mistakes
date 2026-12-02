import psycopg

connection = psycopg.connect("dbname=orders")
connection.execute(statement, (first, second))
connection.execute(render((statement,)))
connection.execute(f"SELECT * FROM {old_table}")
connection.execute(statement, {'i\x64': first})
connection.execute(statement, {b'id': first})
