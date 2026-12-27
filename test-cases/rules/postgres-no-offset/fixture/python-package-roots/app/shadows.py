import django.db

def parameter(django):
    django.db.connection.cursor().execute("SELECT id FROM a OFFSET 1")

def assignment(value):
    django = value
    django.db.connection.cursor().execute("SELECT id FROM a OFFSET 1")

def loop(items):
    for django in items:
        django.db.connection.cursor().execute("SELECT id FROM a OFFSET 1")

def context(manager):
    with manager as django:
        django.db.connection.cursor().execute("SELECT id FROM a OFFSET 1")

def capture(value):
    match value:
        case django:
            django.db.connection.cursor().execute("SELECT id FROM a OFFSET 1")

def nested():
    def django():
        pass
    django.db.connection.cursor().execute("SELECT id FROM a OFFSET 1")

def competing(flag, other):
    if flag:
        import django.conf
    else:
        django = other
    django.db.connection.cursor().execute("SELECT id FROM a OFFSET 1")

def too_early():
    django.db.connection.cursor().execute("SELECT id FROM a OFFSET 1")
    import django.conf
