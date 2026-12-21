def run_queries(dsn, rows, dynamic):
    import psycopg2

    connection = psycopg2.connect(dsn)
    cursor = connection.cursor()
    cursor.execute("""
        SELECT *
        FROM samples
        OFFSET 2
    """)
    cursor.execute(query="SELECT label FROM samples WHERE id::text = 'a' LIMIT 10")
    cursor.executemany("TRUNCATE samples", rows)
    cursor.executemany("SELECT label FROM samples LIMIT 10 OFFSET 3", rows)
    cursor.executemany("SELECT label FROM samples LIMIT 10 OFFSET 4", vars_list=rows)
    cursor.executemany(query="SELECT label FROM samples LIMIT 10 OFFSET 5", vars_list=rows)
    cursor.executemany(vars_list=rows, query="SELECT label FROM samples LIMIT 10 OFFSET 6")
    cursor.execute(dynamic)
    cursor.execute("SELECT label FROM samples LIMIT 10 OFFSET 11", (1,))
    cursor.executemany("SELECT label FROM samples WHERE label = %s OFFSET 12", rows)
    cursor.executemany("SELECT label FROM samples LIMIT 10 OFFSET 13", *rows)
    cursor.executemany(dynamic, rows)


def context_managers(dsn):
    from psycopg2 import connect as open_db

    with open_db(dsn) as conn:
        with conn.cursor() as cur:
            cur.execute("SELECT label FROM samples LIMIT 10 OFFSET 7")
        with conn.cursor() as cur2:
            cur2.execute("SELECT label FROM samples LIMIT 10 OFFSET 8")


def aliased_and_submodule(dsn):
    import psycopg2 as pg
    import psycopg2.extras

    pg.connect(dsn).cursor().execute("SELECT label FROM samples LIMIT 10 OFFSET 9")
    psycopg2.connect(dsn).cursor().execute("SELECT label FROM samples LIMIT 10 OFFSET 10")
