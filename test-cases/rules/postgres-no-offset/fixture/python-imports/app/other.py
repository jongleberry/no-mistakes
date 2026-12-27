from django.db import connection, transaction

def rows(connection):
    with connection.cursor() as cursor:
        cursor.execute("SELECT id FROM a ORDER BY id LIMIT 10 OFFSET 20")

@transaction.atomic
def draw(canvas):
    with canvas.cursor() as cursor:
        cursor.execute("SELECT id FROM a ORDER BY id LIMIT 10 OFFSET 20")
