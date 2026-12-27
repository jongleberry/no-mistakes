if enabled:
    import psycopg2 as patched
patched.connect = replacement

def replaced_method():
    patched.connect("").cursor().execute("SELECT 12")
