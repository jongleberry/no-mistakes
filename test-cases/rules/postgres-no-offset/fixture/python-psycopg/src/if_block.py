def route(first, second):
    if first:
        def first_branch(dsn):
            from psycopg import connect
            connect(dsn).execute("SELECT email FROM accounts LIMIT 10 OFFSET 40")
    elif second:
        def second_branch(dsn):
            from psycopg import connect
            connect(dsn).execute("SELECT email FROM accounts LIMIT 10 OFFSET 41")
    else:
        if first is None:
            class Fallback:
                def load(self, dsn):
                    from psycopg import connect
                    connect(dsn).execute("SELECT email FROM accounts LIMIT 10 OFFSET 42")


def branch_binding(flag, dsn):
    if flag:
        from psycopg import connect
    connect(dsn).execute("SELECT email FROM accounts LIMIT 10 OFFSET 57")
