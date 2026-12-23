import psycopg


def read(cursor):
    cursor.execute("SELECT count(flag) FROM jobs WHERE updated_at < %s")
