# Django migration reference

Django 5.2 produced the saved SQL with the PostgreSQL backend. From this
directory, use a virtual environment with Django 5.2 and psycopg, and set
`PGDATABASE` to the name of a disposable local PostgreSQL database. The settings
modules select independent migration histories.

```sh
for name in 0001_initial 0002_fields 0002_table 0003_merge; do
  python -B -m django sqlmigrate shop "$name" --settings=settings >"sqlmigrate/$name.sql"
done
python -B -m django sqlmigrate shop 0001_keys --settings=key_settings >implicit/0001_keys.sql
python -B -m django sqlmigrate audit 0001_history --settings=audit_settings >audit/history.sql
```

Use an empty scratch database for the rename case. Django looks up the existing
index by column during the final alteration, so apply the earlier migrations
before asking for its SQL.

```sh
for name in 0001_create 0002_rename; do
  python -B -m django sqlmigrate shop "$name" --settings=rename_settings >"rename/$name.sql"
  python -B -m django migrate shop "$name" --settings=rename_settings
done
python -B -m django sqlmigrate shop 0003_alter --settings=rename_settings >rename/0003_alter.sql
```

The Rust tests compare projected tables after each migration, then compare a
cross-app dependent and a separate project with implicit keys. The intentionally
incomplete inputs in `cases/` are outside Django's migration modules.

The forms case uses a synthetic user model with a custom table name. Start with
an empty PostgreSQL database. Django needs the existing unique constraint to
generate the removal in the last step.

```sh
for pair in "audit 0001_member" "shop 0001_entry" "shop 0002_drop"; do
  set -- $pair
  python -B -m django sqlmigrate "$1" "$2" --settings=forms_settings >"sqlmigrate/$2.sql"
  python -B -m django migrate "$1" "$2" --settings=forms_settings
done
```
