# A Python lock is outside the Rust SQLx transaction proof.
def lock_rows(cursor):
    cursor.execute("SELECT id FROM python_items WHERE id = %s FOR UPDATE", [1])
