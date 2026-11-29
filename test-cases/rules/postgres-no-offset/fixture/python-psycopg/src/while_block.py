def poll(active):
    while active():
        def load(dsn):
            from psycopg import connect
            connect(dsn).execute("SELECT email FROM accounts LIMIT 10 OFFSET 53")
    else:
        def on_stop(dsn):
            from psycopg import connect
            connect(dsn).execute("SELECT email FROM accounts LIMIT 10 OFFSET 54")
