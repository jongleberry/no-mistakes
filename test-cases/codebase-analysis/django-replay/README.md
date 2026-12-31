# Django migration reference

Django 5.2 produced the saved SQL with the PostgreSQL backend. From this
directory, use a virtual environment with Django 5.2 and psycopg, and a local
PostgreSQL database named `voucha_tmp_django9899`. The settings select that
database. The three settings modules represent independent migration histories.

```sh
for name in 0001_initial 0002_fields 0002_table 0003_merge; do
  python -B -m django sqlmigrate shop "$name" --settings=settings >"sqlmigrate/$name.sql"
done
python -B -m django sqlmigrate shop 0001_keys --settings=key_settings >implicit/0001_keys.sql
python -B -m django sqlmigrate audit 0001_history --settings=audit_settings >audit/history.sql
```

The Rust tests compare projected tables after each migration, then compare a
cross-app dependent and a separate project with implicit keys. The intentionally
incomplete inputs in `cases/` are outside Django's migration modules.
