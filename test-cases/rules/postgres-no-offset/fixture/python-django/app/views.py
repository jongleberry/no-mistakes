import django.db
import django.db as database
from django import db as backend
import psycopg2

def rows():
    with database.transaction.atomic(), django.db.connection.cursor() as cursor:
        cursor.execute("SELECT id FROM a OFFSET 20")

def page():
    cursor = database.connection.cursor()
    cursor.execute("SELECT id FROM a OFFSET 10")

def search(query):
    backend.connection.cursor().execute(query)

def controls(database, canvas):
    database.connection.cursor().execute("SELECT id FROM a OFFSET 1")
    canvas.execute("SELECT id FROM a OFFSET 2")
    psycopg2.connect("").cursor().execute("SELECT id FROM a OFFSET 3")
    cursor = backend.connection.cursor()
    cursor = canvas
    cursor.execute("SELECT id FROM a OFFSET 4")
