from django.db import connection
import psycopg2 as db

class Report:
    def rows(self):
        with connection.cursor() as cursor:
            cursor.execute("SELECT id FROM a ORDER BY id LIMIT 10 OFFSET 20")

def local_rows():
    with db.connect("").cursor() as cursor:
        cursor.execute("SELECT id FROM a ORDER BY id LIMIT 10 OFFSET 20")

import sqlite3 as db
