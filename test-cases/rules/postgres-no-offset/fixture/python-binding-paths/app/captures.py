from django.db import connection
match subject:
    case connection if False:
        pass
    case _:
        connection.cursor().execute("SELECT id FROM a OFFSET 20")
