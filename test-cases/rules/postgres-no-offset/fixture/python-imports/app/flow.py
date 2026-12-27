from django.db import connection
import psycopg2

def loader():
    def rows(ids, query):
        if not ids:
            return []
        with connection.cursor() as cursor:
            try:
                if ids:
                    cursor.execute(query)
            finally:
                cursor.execute("SELECT id FROM a LIMIT 10 OFFSET 20")
    return rows

def replaced():
    with psycopg2.connect("").cursor() as cursor:
        cursor.execute("SELECT id FROM a LIMIT 10 OFFSET 20")

try:
    import settings
except ImportError:
    settings = None

for item in []:
    print(item)
while settings:
    break
match settings:
    case None:
        pass
with open("settings") as stream:
    print(stream.read())
if settings:
    import sqlite3 as psycopg2
