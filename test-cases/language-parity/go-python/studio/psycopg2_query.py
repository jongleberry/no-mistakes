import psycopg2

connection = psycopg2.connect("dbname=palette")
cursor = connection.cursor()
cursor.execute("SELECT id FROM colors OFFSET 3")
