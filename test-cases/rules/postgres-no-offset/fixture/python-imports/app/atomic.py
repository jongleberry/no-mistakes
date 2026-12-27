from django.db import connection, transaction

def rows():
    with transaction.atomic():
        with connection.cursor() as cursor:
            cursor.execute("SELECT id FROM a LIMIT 10 OFFSET 20")
