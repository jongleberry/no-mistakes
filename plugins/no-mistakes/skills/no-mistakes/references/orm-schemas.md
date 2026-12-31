<!-- cspell:ignore PGHOST PGPORT PGUSER PGDATABASE createdb libpq psycopg noinput sqlalchemy knexfile Ecto dropdb -->

# PostgreSQL schemas from ORM migrations

Start with the migration files. If they contain plain forward SQL (usual for
Prisma and Drizzle), point `postgresCatalog.sqlInclude` or the project's
PostgreSQL `sqlInclude` at those files. Replay orders them by directory and
filename, not by glob order; if your migrator applies them in another order,
use a migrated database instead. Replay needs no
database for facts it can prove. Exclude rollback scripts. For migrations
written in code, let the project's own migrator build a scratch database.
no-mistakes does not parse ORM models or migration code for schema facts.

When a schema rule skips for lack of evidence, the warning “Django migrations
were found but were not used as schema evidence” means the checker recognized
Django migration classes and recommends `no-mistakes postgres catalog`.
A separate warning names any migration file it could not read or parse during detection.

## Create and verify a local target

Install `psql` and the PostgreSQL client utilities. Use a dedicated local
server with the production PostgreSQL major version and extension packages.
Enable the same extensions in the scratch database if migrations expect them
to exist already. Never use a shared or production database.

In a clean shell with local authentication configured, adapt this example
to your dedicated server. Pick a fresh name and stop if creation fails.

```sh
export PGHOST=127.0.0.1 PGPORT=5432 PGUSER=local_migrator
export PGDATABASE=scratch_orm_example
createdb "$PGDATABASE"
```

Set `DATABASE_URL` in the environment through your local secrets manager or
a private environment file. Use a libpq `postgresql://` URL for the same
host, port, role and database. Never pass the URL on the command line or log
it. Keep a separate ORM setting if needed. For SQLAlchemy, replace
`postgresql+psycopg://` with `postgresql://` in the libpq copy. Remove Prisma's
`schema` query parameter there and select the schema below.

Load the settings the migration command actually uses, including environment
overrides, routers and any additional databases. Inspect only the resolved
host, port, database and role. Stop on any unexpected target. For example,
inspect Django's `connections["default"].settings_dict` keys `HOST`, `PORT`,
`NAME` and `USER`. Setting `DATABASE_URL` alone has no effect unless the
project reads it. Through the ORM connection and separately through
`psql` with the local PG variables above, compare the results of

```sql
SELECT current_database(), current_user, inet_server_addr(), inet_server_port();
```

For Unix sockets the address and port may be null. Verify the socket directory
as well. Review migration hooks and isolate external services before running
application code.

## Apply the project's migrations

Run from the project root with its dependencies installed. Substitute the
project's paths and environment. The tool links cover the migration commands.

| Tool | Command | Database selection |
| --- | --- | --- |
| [Django](https://docs.djangoproject.com/en/5.2/topics/db/multi-db/) | `python manage.py migrate --noinput` | `DATABASES["default"]` or alias selected by `--database` |
| [Alembic / SQLAlchemy](https://alembic.sqlalchemy.org/en/latest/tutorial.html) | `alembic upgrade head` | `sqlalchemy.url` in `alembic.ini` unless `env.py` supplies the engine or connection |
| [TypeORM](https://typeorm.io/docs/migrations/executing/) | `pnpm exec typeorm migration:run -d dist/data-source.js` | Exported DataSource's `url` or connection fields in the compiled file |
| [Sequelize v6](https://sequelize.org/docs/v6/other-topics/migrations/) | `pnpm exec sequelize-cli db:migrate` | Active environment in `config/config.json` (default `development`), including `host` and `database` |
| [Knex](https://knexjs.org/guide/migrations) | `pnpm exec knex migrate:latest --knexfile knexfile.cjs --env development` | Selected environment's `connection` in the named file |
| [Active Record](https://guides.rubyonrails.org/command_line.html) | `bin/rails db:migrate` | Rails environment's `config/database.yml` merged with `DATABASE_URL` |
| [Ecto](https://hexdocs.pm/ecto_sql/Mix.Tasks.Ecto.Migrate.html) | `mix ecto.migrate` | Each configured Repo's `:url` or connection settings for the active Mix environment |
| [EF Core](https://learn.microsoft.com/ef/core/cli/dotnet) | `dotnet ef database update` | Design-time DbContext connection string (select context with `--context`) |
| [Prisma](https://www.prisma.io/docs/cli/v7/migrate/deploy) | `pnpm exec prisma migrate deploy` | Prisma 7 `datasource.url` in `prisma.config.ts` |
| [Drizzle](https://orm.drizzle.team/docs/drizzle-kit-migrate) | `pnpm exec drizzle-kit migrate` | `dbCredentials.url` in `drizzle.config.ts` |

Stop on migration errors. Confirm the expected tables exist before checking.

## Check live or save a catalog

Enable a schema rule in `.no-mistakes.yml`. For example, to check indexes
(including implicit foreign-key indexes created by Django), use

```yaml
rules:
  - rule: postgres-redundant-index
    scope: repository
    options:
      useSchemaCatalog: true
```

For an immediate check without a file, run

```sh
no-mistakes check --connection-env DATABASE_URL
```

For offline use or CI jobs without PostgreSQL, generate a complete catalog
once in the migration job. For example, for schema `public`, run

```sh
no-mistakes postgres catalog --connection-env DATABASE_URL --schema public --coverage complete --output schema.json
```

Add `schemaCatalogPath: schema.json` alongside `useSchemaCatalog` above and
run `no-mistakes check` without the connection flag. For rules inheriting
project PostgreSQL settings, set `projects.<name>.postgres.schemaCatalogPath`
there instead. Check for skip warnings in either mode.

Live checks select one schema via `postgresCatalog.schema` (default `public`).
For several schemas, run separately with each schema selected. For saved
checks, repeat generation with each exact `--schema` name and a distinct
output file. Point each corresponding project or rule at its own file.
Keep each catalog intact. See [catalog options](docs/cli/postgres-catalog.md).

## Interpret and refresh

The catalog includes migration history tables. To omit them from
[finite text column](rules/postgres-finite-text-columns.md) findings, set
`ignoreTablePatterns: ['^(django_migrations|alembic_version|knex_migrations|knex_migrations_lock)$']`
in that rule's options. Use actual table names and the specific rule's
exceptions. For [redundant indexes](rules/postgres-redundant-index.md),
`allowedIndexes` takes individual `table.index` entries. Leave the catalog
unchanged. Query checks only see SQL recoverable from
[configured executors](postgres-source.md). ORM-generated runtime queries
remain outside that coverage.

After migration changes, rebuild from an empty database and regenerate the
catalog. In CI use the same tool versions, schema and extensions. The catalog
records the database name, so use a stable name on an isolated server or
supply the same intended `--current-database` during both generations.
Fail on generation errors, then run `git diff --exit-code -- schema.json`
against the tracked file to catch stale output.

On success or failure, close connections and verify the dedicated local host,
port and scratch name again. Drop only the database you created.

```sh
dropdb -h "$PGHOST" -p "$PGPORT" -U "$PGUSER" "$PGDATABASE"
unset DATABASE_URL PGDATABASE
```
