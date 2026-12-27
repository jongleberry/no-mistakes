import sqlalchemy.engine

def rows():
    import sqlalchemy.orm
    with sqlalchemy.create_engine(url).connect() as conn:
        conn.execute(sqlalchemy.text("SELECT id FROM a OFFSET 1"))

def outer():
    def inner():
        import sqlalchemy.orm
        with sqlalchemy.create_engine(url).connect() as conn:
            conn.execute(sqlalchemy.text("SELECT id FROM a OFFSET 1"))

class Body:
    import sqlalchemy.orm
    with sqlalchemy.create_engine(url).connect() as conn:
        conn.execute(sqlalchemy.text("SELECT id FROM a OFFSET 1"))

class Service:
    def method(self):
        import sqlalchemy.orm
        with sqlalchemy.create_engine(url).connect() as conn:
            conn.execute(sqlalchemy.text("SELECT id FROM a OFFSET 1"))

def before(items):
    import sqlalchemy.orm
    for item in items:
        with sqlalchemy.create_engine(url).connect() as conn:
            conn.execute(sqlalchemy.text("SELECT id FROM a OFFSET 1"))

def inside(items):
    for item in items:
        import sqlalchemy.orm
        with sqlalchemy.create_engine(url).connect() as conn:
            conn.execute(sqlalchemy.text("SELECT id FROM a OFFSET 1"))

def conditional(flag):
    if flag:
        import sqlalchemy.orm
    with sqlalchemy.create_engine(url).connect() as conn:
        conn.execute(sqlalchemy.text("SELECT id FROM a OFFSET 1"))

def attempt():
    try:
        import sqlalchemy.orm
    except ImportError:
        pass
    with sqlalchemy.create_engine(url).connect() as conn:
        conn.execute(sqlalchemy.text("SELECT id FROM a OFFSET 1"))
