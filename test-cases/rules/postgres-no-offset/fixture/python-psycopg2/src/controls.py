def unrelated_and_connection_calls(dsn, rows, other):
    import psycopg2

    other.execute("SELECT * FROM samples OFFSET 20")
    other.executemany("SELECT * FROM samples OFFSET 21", rows)

    conn = psycopg2.connect(dsn)
    conn.execute("SELECT * FROM samples OFFSET 22")
    conn.executemany("SELECT * FROM samples OFFSET 23", rows)
    with conn.transaction() as tx:
        tx.execute("SELECT * FROM samples OFFSET 24")


def shadowed_driver_and_bindings(dsn, fake_connect, other):
    import psycopg2
    import sqlite3 as psycopg2

    psycopg2.connect(dsn).cursor().execute("SELECT label FROM samples LIMIT 10 OFFSET 25")

    from psycopg2 import connect
    connect = fake_connect
    connect(dsn).cursor().execute("SELECT label FROM samples LIMIT 10 OFFSET 26")

    from .psycopg2 import connect as rel_connect
    rel_connect(dsn).cursor().execute("SELECT label FROM samples LIMIT 10 OFFSET 27")

    import psycopg2.extras as extras
    extras.connect(dsn).cursor().execute("SELECT label FROM samples LIMIT 10 OFFSET 28")


def reassigned_and_closed_cursors(dsn, other):
    from psycopg2 import connect

    conn = connect(dsn)
    cursor = conn.cursor()
    cursor = other
    cursor.execute("SELECT label FROM samples LIMIT 10 OFFSET 29")

    with conn.cursor() as scoped_cursor:
        pass
    scoped_cursor.execute("SELECT label FROM samples LIMIT 10 OFFSET 30")

    with connect(dsn) as scoped_conn:
        pass
    scoped_conn.cursor().execute("SELECT label FROM samples LIMIT 10 OFFSET 31")


def psycopg3_cross_driver_control(dsn):
    import psycopg

    psycopg.connect(dsn).cursor().execute("SELECT label FROM samples LIMIT 10 OFFSET 32")
