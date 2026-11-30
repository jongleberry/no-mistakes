def render(dsn):
    from psycopg import connect

    connection = connect(dsn)
    connection.execute("SELECT email FROM accounts LIMIT 10 OFFSET 35")
    return f"{connection.execute("SELECT email FROM accounts LIMIT 10 OFFSET 36")}"
