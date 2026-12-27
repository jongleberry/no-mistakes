import django.conf

def sibling_only():
    django.db.connection.cursor().execute("SELECT id FROM a OFFSET 3")
