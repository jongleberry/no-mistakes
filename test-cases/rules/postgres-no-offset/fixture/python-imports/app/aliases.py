from psycopg2 import connect as open_db
from django.db import connection as db

def rows():
    conn = open_db("")
    with conn.cursor() as cursor:
        cursor.execute("SELECT id FROM a ORDER BY id LIMIT 10 OFFSET 20")

def search(query):
    with db.cursor() as cursor:
        cursor.execute(query)

def page(start):
    cursor = db.cursor()
    cursor.execute(sql="SELECT id FROM a ORDER BY id LIMIT 10 OFFSET %s", params=[start])
