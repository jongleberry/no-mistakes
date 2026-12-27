import django.db
import django.conf

def rows(query):
    django.db.connection.cursor().execute("SELECT id FROM a ORDER BY id LIMIT 10 OFFSET 20")
    django.db.connection.cursor().execute(query)


def package():
    import django.db
    import django
    django.db.connection.cursor().execute("SELECT id FROM a OFFSET 10")


def reverse():
    import django.conf
    import django.db
    django.db.connection.cursor().execute("SELECT id FROM a OFFSET 30")


def assigned(other):
    import django.db
    django = other
    django.db.connection.cursor().execute("SELECT id FROM a OFFSET 1")


def aliased():
    import django.db
    import other as django
    django.db.connection.cursor().execute("SELECT id FROM a OFFSET 2")
