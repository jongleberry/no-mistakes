import psycopg2


def report(rows):
    for row in rows:
        print "%s" % row
