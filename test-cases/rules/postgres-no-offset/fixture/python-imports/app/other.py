from app.local import database
from django.db import connection, transaction

def rows(connection):
    with connection.cursor() as cursor:
        cursor.execute("SELECT id FROM a ORDER BY id LIMIT 10 OFFSET 20")

@transaction.atomic
def draw(canvas):
    with canvas.cursor() as cursor:
        cursor.execute("SELECT id FROM a ORDER BY id LIMIT 10 OFFSET 20")

class Report:
    from django.db import connection as database

    def rows(self):
        with database.cursor() as cursor:
            cursor.execute("SELECT id FROM a ORDER BY id LIMIT 10 OFFSET 20")

def unknown(query, canvas):
    with database.cursor() as cursor:
        cursor.execute(query)
    with canvas.cursor() as cursor:
        cursor.execute(query)

def loop(connections):
    for connection in connections:
        connection.cursor().execute("SELECT id FROM a OFFSET 20")
    connection.cursor().execute("SELECT id FROM a OFFSET 20")

def managed(manager):
    with manager as connection:
        connection.cursor().execute("SELECT id FROM a OFFSET 20")

def captured(value):
    match value:
        case {"db": connection}:
            connection.cursor().execute("SELECT id FROM a OFFSET 20")
    connection.cursor().execute("SELECT id FROM a OFFSET 20")

def error():
    try:
        rows(None)
    except ValueError as connection:
        connection.cursor().execute("SELECT id FROM a OFFSET 20")
