import psycopg

connection = psycopg.connect("dbname=palette")
cursor = connection.cursor()
cursor.execute("SELECT id FROM colors OFFSET 3")
