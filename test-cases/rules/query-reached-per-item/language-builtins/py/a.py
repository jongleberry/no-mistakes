
from db import query

def clean(ids):
    out = []
    for i in ids:
        out.append(str(i))
    return out

def imported(ids):
    for i in ids:
        query("SELECT 1", i)
