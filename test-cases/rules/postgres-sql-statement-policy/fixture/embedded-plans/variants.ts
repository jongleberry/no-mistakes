import { run, sql } from "@example/db";

run("INSERT INTO jobs (id) SELECT DISTINCT id FROM pending ON CONFLICT (id) WHERE active DO NOTHING");
run("INSERT INTO jobs (id) SELECT DISTINCT id FROM pending ON CONFLICT (id) DO NOTHING");
const statement = sql`SELECT DISTINCT id FROM pending`;
if (active) statement.append(sql` WHERE active`);
run(statement);
run("SELECT DISTINCT id FROM jobs; DO $$ BEGIN PERFORM set_config('app.test', 'yes', true); END $$;");
run("SELECT DISTINCT id, priority FROM jobs ORDER BY priority FETCH FIRST (10) ROWS WITH TIES; DO $$ BEGIN PERFORM set_config('app.test', 'yes', true); END $$;");
run("SELECT DISTINCT id, priority FROM jobs ORDER BY priority LIMIT (10); DO $$ BEGIN PERFORM set_config('app.test', 'yes', true); END $$;");
run("SELECT DISTINCT id FROM jobs; SELECT U&'\\x' UESCAPE '!'");
run("CREATE RULE r AS ON INSERT TO jobs DO ALSO (INSERT INTO audit SELECT DISTINCT id FROM pending; NOTIFY audit_changed)");
