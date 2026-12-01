from psycopg import connect

def load(dsn):
    connection = connect(dsn)
    connection.execute("SELECT email FROM accounts LIMIT 10 OFFSET 11"
