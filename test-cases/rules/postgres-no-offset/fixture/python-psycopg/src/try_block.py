def handle():
    try:
        def try_body(dsn):
            from psycopg import connect
            connect(dsn).execute("SELECT email FROM accounts LIMIT 10 OFFSET 43")
    except ValueError:
        def on_error(dsn):
            from psycopg import connect
            connect(dsn).execute("SELECT email FROM accounts LIMIT 10 OFFSET 44")
    else:
        def on_success(dsn):
            from psycopg import connect
            connect(dsn).execute("SELECT email FROM accounts LIMIT 10 OFFSET 45")
    finally:
        def cleanup(dsn):
            from psycopg import connect
            connect(dsn).execute("SELECT email FROM accounts LIMIT 10 OFFSET 46")


def handle_group():
    try:
        pass
    except* ValueError:
        def on_group(dsn):
            from psycopg import connect
            connect(dsn).execute("SELECT email FROM accounts LIMIT 10 OFFSET 47")
