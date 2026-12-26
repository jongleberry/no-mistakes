# PostgreSQL 18 source parser survey

The table below records the baseline for `parsePostgresSql` in 0.118.0.
Each input ran as a separate source in a batch. A disposable PostgreSQL 18
cluster checked syntax in read-only mode. The examples assume that named
objects, types and extensions exist. This survey checks grammar and source
facts, without executing migrations or validating their catalog effects.

| Command family | PostgreSQL 18 reference |
| --- | --- |
| Table | [CREATE](https://www.postgresql.org/docs/18/sql-createtable.html) · [ALTER](https://www.postgresql.org/docs/18/sql-altertable.html) · [DROP](https://www.postgresql.org/docs/18/sql-droptable.html) |
| Index | [CREATE](https://www.postgresql.org/docs/18/sql-createindex.html) · [ALTER](https://www.postgresql.org/docs/18/sql-alterindex.html) · [DROP](https://www.postgresql.org/docs/18/sql-dropindex.html) |
| View | [CREATE](https://www.postgresql.org/docs/18/sql-createview.html) · [ALTER](https://www.postgresql.org/docs/18/sql-alterview.html) · [DROP](https://www.postgresql.org/docs/18/sql-dropview.html) |
| Materialized view | [CREATE](https://www.postgresql.org/docs/18/sql-creatematerializedview.html) · [ALTER](https://www.postgresql.org/docs/18/sql-altermaterializedview.html) · [DROP](https://www.postgresql.org/docs/18/sql-dropmaterializedview.html) |
| Type | [CREATE](https://www.postgresql.org/docs/18/sql-createtype.html) · [ALTER](https://www.postgresql.org/docs/18/sql-altertype.html) · [DROP](https://www.postgresql.org/docs/18/sql-droptype.html) |
| Domain | [CREATE](https://www.postgresql.org/docs/18/sql-createdomain.html) · [ALTER](https://www.postgresql.org/docs/18/sql-alterdomain.html) · [DROP](https://www.postgresql.org/docs/18/sql-dropdomain.html) |
| Sequence | [CREATE](https://www.postgresql.org/docs/18/sql-createsequence.html) · [ALTER](https://www.postgresql.org/docs/18/sql-altersequence.html) · [DROP](https://www.postgresql.org/docs/18/sql-dropsequence.html) |
| Function | [CREATE](https://www.postgresql.org/docs/18/sql-createfunction.html) · [ALTER](https://www.postgresql.org/docs/18/sql-alterfunction.html) · [DROP](https://www.postgresql.org/docs/18/sql-dropfunction.html) |
| Trigger | [CREATE](https://www.postgresql.org/docs/18/sql-createtrigger.html) · [ALTER](https://www.postgresql.org/docs/18/sql-altertrigger.html) · [DROP](https://www.postgresql.org/docs/18/sql-droptrigger.html) |
| Policy | [CREATE](https://www.postgresql.org/docs/18/sql-createpolicy.html) · [ALTER](https://www.postgresql.org/docs/18/sql-alterpolicy.html) · [DROP](https://www.postgresql.org/docs/18/sql-droppolicy.html) |
| Query tables | [CREATE TABLE AS](https://www.postgresql.org/docs/18/sql-createtableas.html) |
| Access privileges | [GRANT](https://www.postgresql.org/docs/18/sql-grant.html) |

Partition creation and attachment are part of CREATE TABLE and ALTER TABLE.
The survey sampled documented forms independently. It does not cover every
combination of optional clauses. The rows include 451 probes, of which
183 produced diagnostics and four lost DROP facts. A dash means the baseline
reported no syntax error or missing statement kind. Untyped utility statements
may legitimately have kind `other`. Consult the saved regression tests for
the expected typed fields.

| Input | 0.118.0 result |
| --- | --- |
| `CREATE TABLE t  ();` | — |
| `CREATE TABLE t (a int) INHERITS (p,q);` | — |
| `CREATE TABLE t (a int) USING heap;` | Expected statement delimiter, found USING |
| `CREATE TABLE t (a int) WITH (fillfactor=75);` | — |
| `CREATE TABLE t (a int) WITHOUT OIDS;` | sql parser error: Expected: ROWID, found: OIDS at Line: 1, Column: 32 |
| `CREATE TABLE t (a int) TABLESPACE ts;` | — |
| `CREATE TABLE t OF typ;` | Expected statement delimiter, found OF |
| `CREATE TABLE t OF typ (a WITH OPTIONS NOT NULL, PRIMARY KEY (a));` | Expected statement delimiter, found OF |
| `CREATE TABLE t (a int) PARTITION BY RANGE (a);` | — |
| `CREATE TABLE t (a text) PARTITION BY LIST ((lower(a)) COLLATE "C" text_ops);` | sql parser error: Expected: ), found: text_ops at Line: 1, Column: 67 |
| `CREATE TABLE t (a int) PARTITION BY HASH (a);` | — |
| `CREATE TABLE t (a text COMPRESSION pglz COLLATE "C");` | sql parser error: Expected: ',' or ')' after column definition, found: COMPRESSION at Line: 1, Column: 24 |
| `CREATE TABLE t (a text STORAGE EXTENDED COMPRESSION lz4);` | sql parser error: Expected: ',' or ')' after column definition, found: STORAGE at Line: 1, Column: 24 |
| `CREATE TABLE t (a text STORAGE DEFAULT);` | sql parser error: Expected: ',' or ')' after column definition, found: STORAGE at Line: 1, Column: 24 |
| `CREATE TABLE t (a int NULL DEFAULT 1);` | — |
| `CREATE TABLE t (a int CONSTRAINT nn NOT NULL NO INHERIT);` | sql parser error: Expected: ',' or ')' after column definition, found: NO at Line: 1, Column: 46 |
| `CREATE TABLE t (a int CHECK (a>0) NO INHERIT);` | — |
| `CREATE TABLE t (a int GENERATED ALWAYS AS IDENTITY);` | — |
| `CREATE TABLE t (a int GENERATED BY DEFAULT AS IDENTITY (START WITH 2 INCREMENT BY 3));` | — |
| `CREATE TABLE t (a int UNIQUE NULLS NOT DISTINCT);` | — |
| `CREATE TABLE t (a int REFERENCES p(a) MATCH FULL ON DELETE SET DEFAULT ON UPDATE CASCADE DEFERRABLE INITIALLY DEFERRED);` | — |
| `CREATE TABLE t (a int REFERENCES p NOT ENFORCED);` | — |
| `CREATE TABLE t (a int REFERENCES p MATCH SIMPLE ON DELETE RESTRICT ON UPDATE NO ACTION);` | — |
| `CREATE TABLE t (a int REFERENCES p MATCH PARTIAL);` | — |
| `CREATE TABLE t (a int,b int GENERATED ALWAYS AS (a+1));` | — |
| `CREATE TABLE t (a int,b int GENERATED ALWAYS AS (a+1) STORED);` | — |
| `CREATE TABLE t (a int,b int GENERATED ALWAYS AS (a+1) VIRTUAL);` | — |
| `CREATE TABLE t (LIKE p INCLUDING COMMENTS);` | sql parser error: Expected: ), found: INCLUDING at Line: 1, Column: 24 |
| `CREATE TABLE t (LIKE p INCLUDING COMPRESSION);` | sql parser error: Expected: ), found: INCLUDING at Line: 1, Column: 24 |
| `CREATE TABLE t (LIKE p INCLUDING CONSTRAINTS);` | sql parser error: Expected: ), found: INCLUDING at Line: 1, Column: 24 |
| `CREATE TABLE t (LIKE p INCLUDING DEFAULTS);` | — |
| `CREATE TABLE t (LIKE p INCLUDING GENERATED);` | sql parser error: Expected: ), found: INCLUDING at Line: 1, Column: 24 |
| `CREATE TABLE t (LIKE p INCLUDING IDENTITY);` | sql parser error: Expected: ), found: INCLUDING at Line: 1, Column: 24 |
| `CREATE TABLE t (LIKE p INCLUDING INDEXES);` | sql parser error: Expected: ), found: INCLUDING at Line: 1, Column: 24 |
| `CREATE TABLE t (LIKE p INCLUDING STATISTICS);` | sql parser error: Expected: ), found: INCLUDING at Line: 1, Column: 24 |
| `CREATE TABLE t (LIKE p INCLUDING STORAGE);` | sql parser error: Expected: ), found: INCLUDING at Line: 1, Column: 24 |
| `CREATE TABLE t (LIKE p INCLUDING ALL EXCLUDING INDEXES);` | sql parser error: Expected: ), found: INCLUDING at Line: 1, Column: 24 |
| `CREATE TABLE t (a int,b daterange, CONSTRAINT ck CHECK (a>0) NO INHERIT);` | — |
| `CREATE TABLE t (a int,b daterange, CHECK (a>0) NOT ENFORCED);` | — |
| `CREATE TABLE t (a int,b daterange, CHECK (a>0) ENFORCED);` | — |
| `CREATE TABLE t (a int,b daterange, CONSTRAINT nn NOT NULL a NO INHERIT);` | sql parser error: Expected: PRIMARY, UNIQUE, FOREIGN, CHECK, or EXCLUDE, found: NOT at Line: 1, Column: 50 |
| `CREATE TABLE t (a int,b daterange, UNIQUE NULLS DISTINCT (a) INCLUDE (b) WITH (fillfactor=80) USING INDEX TABLESPACE ts);` | sql parser error: Expected: ',' or ')' after column definition, found: WITH at Line: 1, Column: 74 |
| `CREATE TABLE t (a int,b daterange, PRIMARY KEY (a,b WITHOUT OVERLAPS));` | sql parser error: Expected: ), found: OVERLAPS at Line: 1, Column: 61 |
| `CREATE TABLE t (a int,b daterange, UNIQUE (a,b WITHOUT OVERLAPS));` | sql parser error: Expected: ), found: OVERLAPS at Line: 1, Column: 56 |
| `CREATE TABLE t (a int,b daterange, EXCLUDE USING gist (b WITH &&) WHERE (a>0));` | — |
| `CREATE TABLE t (a int,b daterange, FOREIGN KEY (a, PERIOD b) REFERENCES p(a, PERIOD b));` | sql parser error: Expected: ), found: b at Line: 1, Column: 59 |
| `CREATE TABLE t (a int,b daterange, FOREIGN KEY (a) REFERENCES p(a) ON DELETE SET NULL (a));` | sql parser error: Expected: ',' or ')' after column definition, found: ( at Line: 1, Column: 87 |
| `CREATE TABLE t (a int,b daterange, FOREIGN KEY (a) REFERENCES p(a) ON DELETE SET DEFAULT (a));` | sql parser error: Expected: ',' or ')' after column definition, found: ( at Line: 1, Column: 90 |
| `CREATE TABLE t (a int,b daterange, FOREIGN KEY (a) REFERENCES p(a) NOT DEFERRABLE INITIALLY IMMEDIATE NOT ENFORCED);` | — |
| `ALTER TABLE t ADD CONSTRAINT ck CHECK (a>0) NO INHERIT;` | — |
| `ALTER TABLE t ADD CHECK (a>0) NOT ENFORCED;` | — |
| `ALTER TABLE t ADD CHECK (a>0) ENFORCED;` | — |
| `ALTER TABLE t ADD CONSTRAINT nn NOT NULL a NO INHERIT;` | sql parser error: Expected: PRIMARY, UNIQUE, FOREIGN, CHECK, or EXCLUDE, found: NOT at Line: 1, Column: 33 |
| `ALTER TABLE t ADD UNIQUE NULLS DISTINCT (a) INCLUDE (b) WITH (fillfactor=80) USING INDEX TABLESPACE ts;` | Expected statement delimiter, found WITH |
| `ALTER TABLE t ADD PRIMARY KEY (a,b WITHOUT OVERLAPS);` | sql parser error: Expected: ), found: OVERLAPS at Line: 1, Column: 44 |
| `ALTER TABLE t ADD UNIQUE (a,b WITHOUT OVERLAPS);` | sql parser error: Expected: ), found: OVERLAPS at Line: 1, Column: 39 |
| `ALTER TABLE t ADD EXCLUDE USING gist (b WITH &&) WHERE (a>0);` | — |
| `ALTER TABLE t ADD FOREIGN KEY (a, PERIOD b) REFERENCES p(a, PERIOD b);` | sql parser error: Expected: ), found: b at Line: 1, Column: 42 |
| `ALTER TABLE t ADD FOREIGN KEY (a) REFERENCES p(a) ON DELETE SET NULL (a);` | Expected statement delimiter, found ( |
| `ALTER TABLE t ADD FOREIGN KEY (a) REFERENCES p(a) ON DELETE SET DEFAULT (a);` | Expected statement delimiter, found ( |
| `ALTER TABLE t ADD FOREIGN KEY (a) REFERENCES p(a) NOT DEFERRABLE INITIALLY IMMEDIATE NOT ENFORCED;` | — |
| `CREATE TABLE t PARTITION OF p DEFAULT;` | — |
| `CREATE TABLE t PARTITION OF p FOR VALUES IN (1,2,NULL);` | — |
| `CREATE TABLE t PARTITION OF p FOR VALUES FROM (MINVALUE) TO (5);` | — |
| `CREATE TABLE t PARTITION OF p FOR VALUES FROM (5) TO (MAXVALUE);` | — |
| `CREATE TABLE t PARTITION OF p FOR VALUES WITH (MODULUS 4, REMAINDER 1);` | — |
| `CREATE TABLE t PARTITION OF p (a WITH OPTIONS NOT NULL) FOR VALUES IN (1) PARTITION BY HASH (b);` | — |
| `ALTER TABLE p ATTACH PARTITION t DEFAULT;` | sql parser error: Expected: ADD, RENAME, PARTITION, SWAP, DROP, REPLICA IDENTITY, SET, or SET TBLPROPERTIES after ALTER TABLE, found: ATTACH at Line: 1, Column: 15 |
| `ALTER TABLE p ATTACH PARTITION t FOR VALUES IN (1,2,NULL);` | sql parser error: Expected: ADD, RENAME, PARTITION, SWAP, DROP, REPLICA IDENTITY, SET, or SET TBLPROPERTIES after ALTER TABLE, found: ATTACH at Line: 1, Column: 15 |
| `ALTER TABLE p ATTACH PARTITION t FOR VALUES FROM (MINVALUE) TO (5);` | sql parser error: Expected: ADD, RENAME, PARTITION, SWAP, DROP, REPLICA IDENTITY, SET, or SET TBLPROPERTIES after ALTER TABLE, found: ATTACH at Line: 1, Column: 15 |
| `ALTER TABLE p ATTACH PARTITION t FOR VALUES FROM (5) TO (MAXVALUE);` | sql parser error: Expected: ADD, RENAME, PARTITION, SWAP, DROP, REPLICA IDENTITY, SET, or SET TBLPROPERTIES after ALTER TABLE, found: ATTACH at Line: 1, Column: 15 |
| `ALTER TABLE p ATTACH PARTITION t FOR VALUES WITH (MODULUS 4, REMAINDER 1);` | sql parser error: Expected: ADD, RENAME, PARTITION, SWAP, DROP, REPLICA IDENTITY, SET, or SET TBLPROPERTIES after ALTER TABLE, found: ATTACH at Line: 1, Column: 15 |
| `CREATE GLOBAL TEMP TABLE IF NOT EXISTS t (a int) ON COMMIT DROP;` | — |
| `CREATE LOCAL TEMPORARY TABLE t (a int) ON COMMIT DELETE ROWS;` | — |
| `CREATE TEMP TABLE t (a int) ON COMMIT PRESERVE ROWS;` | — |
| `CREATE UNLOGGED TABLE t (a int);` | — |
| `CREATE TABLE t AS SELECT 1 AS a WITH DATA;` | — |
| `CREATE TEMP TABLE t (a) USING heap WITH (fillfactor=80) ON COMMIT DROP TABLESPACE ts AS SELECT 1 WITH NO DATA;` | sql parser error: Expected: a data type name, found: ) at Line: 1, Column: 23 |
| `CREATE TABLE t WITHOUT OIDS AS TABLE p;` | sql parser error: Expected: ROWID, found: OIDS at Line: 1, Column: 24 |
| `CREATE TABLE t AS VALUES (1);` | — |
| `CREATE TABLE t AS EXECUTE q(1);` | sql parser error: Expected: SELECT, VALUES, or a subquery in the query body, found: EXECUTE at Line: 1, Column: 19 |
| `DROP TABLE IF EXISTS t,p CASCADE;` | — |
| `DROP TABLE t RESTRICT;` | — |
| `ALTER TABLE ALL IN TABLESPACE ts OWNED BY u,v SET TABLESPACE ts2 NOWAIT;` | sql parser error: Expected: ADD, RENAME, PARTITION, SWAP, DROP, REPLICA IDENTITY, SET, or SET TBLPROPERTIES after ALTER TABLE, found: IN at Line: 1, Column: 17 |
| `ALTER TABLE IF EXISTS ONLY t ADD COLUMN IF NOT EXISTS c text COLLATE "C" NOT NULL, DROP COLUMN IF EXISTS a CASCADE;` | Expected statement delimiter, found EXISTS |
| `ALTER TABLE t * RENAME COLUMN a TO b;` | sql parser error: Expected: ADD, RENAME, PARTITION, SWAP, DROP, REPLICA IDENTITY, SET, or SET TBLPROPERTIES after ALTER TABLE, found: * at Line: 1, Column: 15 |
| `ALTER TABLE t ALTER COLUMN a SET DATA TYPE text COLLATE "C" USING a::text;` | Expected statement delimiter, found COLLATE |
| `ALTER TABLE t ALTER COLUMN a TYPE bigint USING a::bigint;` | — |
| `ALTER TABLE t ALTER COLUMN a SET DEFAULT 5;` | — |
| `ALTER TABLE t ALTER COLUMN a DROP DEFAULT;` | — |
| `ALTER TABLE t ALTER COLUMN a SET NOT NULL;` | — |
| `ALTER TABLE t ALTER COLUMN a DROP NOT NULL;` | — |
| `ALTER TABLE t ALTER COLUMN a SET EXPRESSION AS (b+1);` | sql parser error: Expected: SET/DROP NOT NULL, SET DEFAULT, SET DATA TYPE, ADD GENERATED, or OPTIONS after ALTER COLUMN, found: SET at Line: 1, Column: 30 |
| `ALTER TABLE t ALTER COLUMN a DROP EXPRESSION IF EXISTS;` | sql parser error: Expected: SET/DROP NOT NULL, SET DEFAULT, SET DATA TYPE, ADD GENERATED, or OPTIONS after ALTER COLUMN, found: DROP at Line: 1, Column: 30 |
| `ALTER TABLE t ALTER COLUMN a ADD GENERATED ALWAYS AS IDENTITY (START WITH 5);` | — |
| `ALTER TABLE t ALTER COLUMN a ADD GENERATED BY DEFAULT AS IDENTITY;` | — |
| `ALTER TABLE t ALTER COLUMN a SET GENERATED ALWAYS;` | sql parser error: Expected: SET/DROP NOT NULL, SET DEFAULT, SET DATA TYPE, ADD GENERATED, or OPTIONS after ALTER COLUMN, found: SET at Line: 1, Column: 30 |
| `ALTER TABLE t ALTER COLUMN a SET GENERATED BY DEFAULT SET INCREMENT BY 5 RESTART WITH 1;` | sql parser error: Expected: SET/DROP NOT NULL, SET DEFAULT, SET DATA TYPE, ADD GENERATED, or OPTIONS after ALTER COLUMN, found: SET at Line: 1, Column: 30 |
| `ALTER TABLE t ALTER COLUMN a SET INCREMENT BY 5;` | sql parser error: Expected: SET/DROP NOT NULL, SET DEFAULT, SET DATA TYPE, ADD GENERATED, or OPTIONS after ALTER COLUMN, found: SET at Line: 1, Column: 30 |
| `ALTER TABLE t ALTER COLUMN a RESTART;` | sql parser error: Expected: SET/DROP NOT NULL, SET DEFAULT, SET DATA TYPE, ADD GENERATED, or OPTIONS after ALTER COLUMN, found: RESTART at Line: 1, Column: 30 |
| `ALTER TABLE t ALTER COLUMN a RESTART WITH 5;` | sql parser error: Expected: SET/DROP NOT NULL, SET DEFAULT, SET DATA TYPE, ADD GENERATED, or OPTIONS after ALTER COLUMN, found: RESTART at Line: 1, Column: 30 |
| `ALTER TABLE t ALTER COLUMN a DROP IDENTITY IF EXISTS;` | sql parser error: Expected: SET/DROP NOT NULL, SET DEFAULT, SET DATA TYPE, ADD GENERATED, or OPTIONS after ALTER COLUMN, found: DROP at Line: 1, Column: 30 |
| `ALTER TABLE t ALTER COLUMN a SET STATISTICS 100;` | sql parser error: Expected: SET/DROP NOT NULL, SET DEFAULT, SET DATA TYPE, ADD GENERATED, or OPTIONS after ALTER COLUMN, found: SET at Line: 1, Column: 30 |
| `ALTER TABLE t ALTER COLUMN a SET STATISTICS DEFAULT;` | sql parser error: Expected: SET/DROP NOT NULL, SET DEFAULT, SET DATA TYPE, ADD GENERATED, or OPTIONS after ALTER COLUMN, found: SET at Line: 1, Column: 30 |
| `ALTER TABLE t ALTER COLUMN a SET (n_distinct=0.5);` | sql parser error: Expected: SET/DROP NOT NULL, SET DEFAULT, SET DATA TYPE, ADD GENERATED, or OPTIONS after ALTER COLUMN, found: SET at Line: 1, Column: 30 |
| `ALTER TABLE t ALTER COLUMN a RESET (n_distinct);` | sql parser error: Expected: SET/DROP NOT NULL, SET DEFAULT, SET DATA TYPE, ADD GENERATED, or OPTIONS after ALTER COLUMN, found: RESET at Line: 1, Column: 30 |
| `ALTER TABLE t ALTER COLUMN a SET STORAGE PLAIN;` | sql parser error: Expected: SET/DROP NOT NULL, SET DEFAULT, SET DATA TYPE, ADD GENERATED, or OPTIONS after ALTER COLUMN, found: SET at Line: 1, Column: 30 |
| `ALTER TABLE t ALTER COLUMN a SET STORAGE EXTERNAL;` | sql parser error: Expected: SET/DROP NOT NULL, SET DEFAULT, SET DATA TYPE, ADD GENERATED, or OPTIONS after ALTER COLUMN, found: SET at Line: 1, Column: 30 |
| `ALTER TABLE t ALTER COLUMN a SET STORAGE EXTENDED;` | sql parser error: Expected: SET/DROP NOT NULL, SET DEFAULT, SET DATA TYPE, ADD GENERATED, or OPTIONS after ALTER COLUMN, found: SET at Line: 1, Column: 30 |
| `ALTER TABLE t ALTER COLUMN a SET STORAGE MAIN;` | sql parser error: Expected: SET/DROP NOT NULL, SET DEFAULT, SET DATA TYPE, ADD GENERATED, or OPTIONS after ALTER COLUMN, found: SET at Line: 1, Column: 30 |
| `ALTER TABLE t ALTER COLUMN a SET STORAGE DEFAULT;` | sql parser error: Expected: SET/DROP NOT NULL, SET DEFAULT, SET DATA TYPE, ADD GENERATED, or OPTIONS after ALTER COLUMN, found: SET at Line: 1, Column: 30 |
| `ALTER TABLE t ALTER COLUMN a SET COMPRESSION pglz;` | sql parser error: Expected: SET/DROP NOT NULL, SET DEFAULT, SET DATA TYPE, ADD GENERATED, or OPTIONS after ALTER COLUMN, found: SET at Line: 1, Column: 30 |
| `ALTER TABLE t ADD CONSTRAINT ck CHECK (a>0) NOT VALID;` | — |
| `ALTER TABLE t ADD CONSTRAINT pk PRIMARY KEY USING INDEX i DEFERRABLE INITIALLY IMMEDIATE;` | — |
| `ALTER TABLE t ADD UNIQUE USING INDEX i;` | — |
| `ALTER TABLE t ALTER CONSTRAINT c DEFERRABLE INITIALLY DEFERRED;` | sql parser error: Expected: SET/DROP NOT NULL, SET DEFAULT, SET DATA TYPE, ADD GENERATED, or OPTIONS after ALTER COLUMN, found: c at Line: 1, Column: 32 |
| `ALTER TABLE t ALTER CONSTRAINT c ENFORCED;` | sql parser error: Expected: SET/DROP NOT NULL, SET DEFAULT, SET DATA TYPE, ADD GENERATED, or OPTIONS after ALTER COLUMN, found: c at Line: 1, Column: 32 |
| `ALTER TABLE t ALTER CONSTRAINT c NOT ENFORCED;` | sql parser error: Expected: SET/DROP NOT NULL, SET DEFAULT, SET DATA TYPE, ADD GENERATED, or OPTIONS after ALTER COLUMN, found: c at Line: 1, Column: 32 |
| `ALTER TABLE t ALTER CONSTRAINT c INHERIT;` | sql parser error: Expected: SET/DROP NOT NULL, SET DEFAULT, SET DATA TYPE, ADD GENERATED, or OPTIONS after ALTER COLUMN, found: c at Line: 1, Column: 32 |
| `ALTER TABLE t ALTER CONSTRAINT c NO INHERIT;` | sql parser error: Expected: SET/DROP NOT NULL, SET DEFAULT, SET DATA TYPE, ADD GENERATED, or OPTIONS after ALTER COLUMN, found: c at Line: 1, Column: 32 |
| `ALTER TABLE t VALIDATE CONSTRAINT c;` | — |
| `ALTER TABLE t DROP CONSTRAINT IF EXISTS c RESTRICT;` | — |
| `ALTER TABLE t DISABLE TRIGGER ALL;` | — |
| `ALTER TABLE t ENABLE TRIGGER USER;` | — |
| `ALTER TABLE t ENABLE REPLICA TRIGGER tr;` | — |
| `ALTER TABLE t ENABLE ALWAYS TRIGGER tr;` | — |
| `ALTER TABLE t DISABLE RULE r;` | — |
| `ALTER TABLE t ENABLE RULE r;` | — |
| `ALTER TABLE t ENABLE REPLICA RULE r;` | — |
| `ALTER TABLE t ENABLE ALWAYS RULE r;` | — |
| `ALTER TABLE t DISABLE ROW LEVEL SECURITY;` | — |
| `ALTER TABLE t ENABLE ROW LEVEL SECURITY;` | — |
| `ALTER TABLE t FORCE ROW LEVEL SECURITY;` | — |
| `ALTER TABLE t NO FORCE ROW LEVEL SECURITY;` | — |
| `ALTER TABLE t CLUSTER ON i;` | sql parser error: Expected: ADD, RENAME, PARTITION, SWAP, DROP, REPLICA IDENTITY, SET, or SET TBLPROPERTIES after ALTER TABLE, found: CLUSTER at Line: 1, Column: 15 |
| `ALTER TABLE t SET WITHOUT CLUSTER;` | sql parser error: Expected: (, found: WITHOUT at Line: 1, Column: 19 |
| `ALTER TABLE t SET WITHOUT OIDS;` | sql parser error: Expected: (, found: WITHOUT at Line: 1, Column: 19 |
| `ALTER TABLE t SET ACCESS METHOD heap;` | sql parser error: Expected: (, found: ACCESS at Line: 1, Column: 19 |
| `ALTER TABLE t SET ACCESS METHOD DEFAULT;` | sql parser error: Expected: (, found: ACCESS at Line: 1, Column: 19 |
| `ALTER TABLE t SET TABLESPACE ts;` | sql parser error: Expected: (, found: TABLESPACE at Line: 1, Column: 19 |
| `ALTER TABLE t SET LOGGED;` | — |
| `ALTER TABLE t SET UNLOGGED;` | — |
| `ALTER TABLE t SET (fillfactor=80);` | — |
| `ALTER TABLE t RESET (fillfactor);` | — |
| `ALTER TABLE t INHERIT p;` | — |
| `ALTER TABLE t NO INHERIT p;` | — |
| `ALTER TABLE t OF typ;` | sql parser error: Expected: ADD, RENAME, PARTITION, SWAP, DROP, REPLICA IDENTITY, SET, or SET TBLPROPERTIES after ALTER TABLE, found: OF at Line: 1, Column: 15 |
| `ALTER TABLE t NOT OF;` | sql parser error: Expected: ADD, RENAME, PARTITION, SWAP, DROP, REPLICA IDENTITY, SET, or SET TBLPROPERTIES after ALTER TABLE, found: NOT at Line: 1, Column: 15 |
| `ALTER TABLE t OWNER TO u;` | — |
| `ALTER TABLE t OWNER TO CURRENT_ROLE;` | — |
| `ALTER TABLE t OWNER TO CURRENT_USER;` | — |
| `ALTER TABLE t OWNER TO SESSION_USER;` | — |
| `ALTER TABLE t REPLICA IDENTITY DEFAULT;` | — |
| `ALTER TABLE t REPLICA IDENTITY USING INDEX i;` | — |
| `ALTER TABLE t REPLICA IDENTITY FULL;` | — |
| `ALTER TABLE t REPLICA IDENTITY NOTHING;` | — |
| `ALTER TABLE t RENAME CONSTRAINT c TO d;` | — |
| `ALTER TABLE t RENAME TO u;` | — |
| `ALTER TABLE t SET SCHEMA s;` | sql parser error: Expected: (, found: SCHEMA at Line: 1, Column: 19 |
| `ALTER TABLE t DETACH PARTITION p;` | sql parser error: Expected: ADD, RENAME, PARTITION, SWAP, DROP, REPLICA IDENTITY, SET, or SET TBLPROPERTIES after ALTER TABLE, found: DETACH at Line: 1, Column: 15 |
| `ALTER TABLE t DETACH PARTITION p CONCURRENTLY;` | sql parser error: Expected: ADD, RENAME, PARTITION, SWAP, DROP, REPLICA IDENTITY, SET, or SET TBLPROPERTIES after ALTER TABLE, found: DETACH at Line: 1, Column: 15 |
| `ALTER TABLE t DETACH PARTITION p FINALIZE;` | sql parser error: Expected: ADD, RENAME, PARTITION, SWAP, DROP, REPLICA IDENTITY, SET, or SET TBLPROPERTIES after ALTER TABLE, found: DETACH at Line: 1, Column: 15 |
| `CREATE INDEX ON t(a);` | — |
| `CREATE INDEX i ON ONLY t(a);` | — |
| `CREATE INDEX i ON t USING btree (a COLLATE "C" text_ops DESC NULLS LAST,b ASC NULLS FIRST);` | — |
| `CREATE INDEX i ON t USING gist (a gist_trgm_ops(siglen=32));` | sql parser error: Expected: ), found: ( at Line: 1, Column: 48 |
| `CREATE INDEX i ON t ((lower(a))) INCLUDE (b);` | — |
| `CREATE INDEX i ON t (a) WITH (fillfactor=80) TABLESPACE ts WHERE a>0;` | Expected statement delimiter, found TABLESPACE |
| `CREATE UNIQUE INDEX CONCURRENTLY IF NOT EXISTS i ON t(a) INCLUDE (b) NULLS NOT DISTINCT WITH (fillfactor=80) TABLESPACE ts WHERE a>0;` | Expected statement delimiter, found TABLESPACE |
| `CREATE UNIQUE INDEX i ON t(a) NULLS DISTINCT;` | — |
| `CREATE UNIQUE INDEX i ON t(a) NULLS NOT DISTINCT;` | — |
| `ALTER INDEX IF EXISTS i RENAME TO j;` | — |
| `ALTER INDEX i SET TABLESPACE ts;` | sql parser error: Expected: RENAME, found: SET at Line: 1, Column: 15 |
| `ALTER INDEX i ATTACH PARTITION j;` | — |
| `ALTER INDEX i DEPENDS ON EXTENSION ext;` | sql parser error: Expected: RENAME, found: DEPENDS at Line: 1, Column: 15 |
| `ALTER INDEX i NO DEPENDS ON EXTENSION ext;` | sql parser error: Expected: RENAME, found: NO at Line: 1, Column: 15 |
| `ALTER INDEX i SET (fillfactor=80);` | sql parser error: Expected: RENAME, found: SET at Line: 1, Column: 15 |
| `ALTER INDEX i RESET (fillfactor);` | sql parser error: Expected: RENAME, found: RESET at Line: 1, Column: 15 |
| `ALTER INDEX i ALTER COLUMN 1 SET STATISTICS 10;` | sql parser error: Expected: RENAME, found: ALTER at Line: 1, Column: 15 |
| `ALTER INDEX ALL IN TABLESPACE ts OWNED BY u,v SET TABLESPACE ts2 NOWAIT;` | sql parser error: Expected: RENAME, found: IN at Line: 1, Column: 17 |
| `DROP INDEX CONCURRENTLY IF EXISTS i RESTRICT;` | Expected statement delimiter, found IF |
| `DROP INDEX i,j CASCADE;` | — |
| `CREATE TABLE t (a int) PARTITION BY LIST (a);` | — |
| `CREATE TABLE t (a text) PARTITION BY LIST ((lower(a)));` | — |
| `CREATE TABLE t (a text) PARTITION BY RANGE (a COLLATE "C");` | — |
| `CREATE TABLE t (a text) PARTITION BY RANGE (a text_ops);` | sql parser error: Expected: ), found: text_ops at Line: 1, Column: 47 |
| `CREATE TABLE t (a text COMPRESSION pglz);` | sql parser error: Expected: ',' or ')' after column definition, found: COMPRESSION at Line: 1, Column: 24 |
| `CREATE TABLE t (a text COLLATE "C");` | — |
| `CREATE TABLE t (LIKE p INCLUDING ALL);` | sql parser error: Expected: ), found: INCLUDING at Line: 1, Column: 24 |
| `CREATE TABLE t (LIKE p EXCLUDING DEFAULTS);` | — |
| `CREATE TABLE t (a int,NOT NULL a);` | sql parser error: Expected: ',' or ')' after column definition, found: a at Line: 1, Column: 32 |
| `CREATE TABLE t (a int,b int, UNIQUE (a) INCLUDE (b));` | — |
| `CREATE TABLE t (a int, UNIQUE (a) WITH (fillfactor=80));` | sql parser error: Expected: ',' or ')' after column definition, found: WITH at Line: 1, Column: 35 |
| `CREATE TABLE t (a int, UNIQUE (a) USING INDEX TABLESPACE ts);` | sql parser error: Expected: ',' or ')' after column definition, found: TABLESPACE at Line: 1, Column: 47 |
| `CREATE TABLE t AS TABLE p;` | — |
| `CREATE TABLE t AS SELECT 1 AS a WITH NO DATA;` | — |
| `CREATE TABLE t (a) AS SELECT 1;` | sql parser error: Expected: a data type name, found: ) at Line: 1, Column: 18 |
| `ALTER TABLE ONLY t ADD COLUMN c int;` | — |
| `ALTER TABLE t ADD COLUMN IF NOT EXISTS c text COLLATE "C" NOT NULL;` | Expected statement delimiter, found EXISTS |
| `ALTER TABLE t DROP COLUMN IF EXISTS a CASCADE;` | — |
| `ALTER TABLE t RENAME COLUMN a TO b;` | — |
| `ALTER TABLE t ALTER COLUMN a SET DATA TYPE text USING a::text;` | — |
| `ALTER TABLE t ALTER COLUMN a TYPE text COLLATE "C";` | Expected statement delimiter, found COLLATE |
| `CREATE INDEX i ON t (a) TABLESPACE ts;` | Expected statement delimiter, found TABLESPACE |
| `CREATE INDEX i ON t (a) WITH (fillfactor=80);` | — |
| `DROP INDEX CONCURRENTLY i;` | Expected statement delimiter, found i |
| `DROP INDEX IF EXISTS i RESTRICT;` | — |
| `DROP TYPE t;` | — |
| `DROP TYPE IF EXISTS t, u CASCADE;` | — |
| `DROP TYPE t RESTRICT;` | — |
| `ALTER TYPE t OWNER TO r;` | sql parser error: Expected: {RENAME TO \| { RENAME \| ADD } VALUE}, found: OWNER at Line: 1, Column: 14 |
| `ALTER TYPE t OWNER TO CURRENT_ROLE;` | sql parser error: Expected: {RENAME TO \| { RENAME \| ADD } VALUE}, found: OWNER at Line: 1, Column: 14 |
| `ALTER TYPE t OWNER TO CURRENT_USER;` | sql parser error: Expected: {RENAME TO \| { RENAME \| ADD } VALUE}, found: OWNER at Line: 1, Column: 14 |
| `ALTER TYPE t OWNER TO SESSION_USER;` | sql parser error: Expected: {RENAME TO \| { RENAME \| ADD } VALUE}, found: OWNER at Line: 1, Column: 14 |
| `ALTER TYPE t RENAME TO u;` | — |
| `ALTER TYPE t SET SCHEMA s;` | sql parser error: Expected: {RENAME TO \| { RENAME \| ADD } VALUE}, found: SET at Line: 1, Column: 14 |
| `DROP DOMAIN t;` | Missing drop fact |
| `DROP DOMAIN IF EXISTS t, u CASCADE;` | Expected statement delimiter, found , |
| `DROP DOMAIN t RESTRICT;` | Missing drop fact |
| `ALTER DOMAIN t OWNER TO r;` | sql parser error: Expected: one of VIEW or MATERIALIZED VIEW or TYPE or COLLATION or TABLE or INDEX or FUNCTION or AGGREGATE or ROLE or POLICY or TRIGGER or CONNECTOR or ICEBERG or FOREIGN TABLE or SCHEMA or USER or OPERATOR, found: DOMAIN at Line: 1, Column: 7 |
| `ALTER DOMAIN t OWNER TO CURRENT_ROLE;` | sql parser error: Expected: one of VIEW or MATERIALIZED VIEW or TYPE or COLLATION or TABLE or INDEX or FUNCTION or AGGREGATE or ROLE or POLICY or TRIGGER or CONNECTOR or ICEBERG or FOREIGN TABLE or SCHEMA or USER or OPERATOR, found: DOMAIN at Line: 1, Column: 7 |
| `ALTER DOMAIN t OWNER TO CURRENT_USER;` | sql parser error: Expected: one of VIEW or MATERIALIZED VIEW or TYPE or COLLATION or TABLE or INDEX or FUNCTION or AGGREGATE or ROLE or POLICY or TRIGGER or CONNECTOR or ICEBERG or FOREIGN TABLE or SCHEMA or USER or OPERATOR, found: DOMAIN at Line: 1, Column: 7 |
| `ALTER DOMAIN t OWNER TO SESSION_USER;` | sql parser error: Expected: one of VIEW or MATERIALIZED VIEW or TYPE or COLLATION or TABLE or INDEX or FUNCTION or AGGREGATE or ROLE or POLICY or TRIGGER or CONNECTOR or ICEBERG or FOREIGN TABLE or SCHEMA or USER or OPERATOR, found: DOMAIN at Line: 1, Column: 7 |
| `ALTER DOMAIN t RENAME TO u;` | sql parser error: Expected: one of VIEW or MATERIALIZED VIEW or TYPE or COLLATION or TABLE or INDEX or FUNCTION or AGGREGATE or ROLE or POLICY or TRIGGER or CONNECTOR or ICEBERG or FOREIGN TABLE or SCHEMA or USER or OPERATOR, found: DOMAIN at Line: 1, Column: 7 |
| `ALTER DOMAIN t SET SCHEMA s;` | sql parser error: Expected: one of VIEW or MATERIALIZED VIEW or TYPE or COLLATION or TABLE or INDEX or FUNCTION or AGGREGATE or ROLE or POLICY or TRIGGER or CONNECTOR or ICEBERG or FOREIGN TABLE or SCHEMA or USER or OPERATOR, found: DOMAIN at Line: 1, Column: 7 |
| `DROP SEQUENCE t;` | — |
| `DROP SEQUENCE IF EXISTS t, u CASCADE;` | — |
| `DROP SEQUENCE t RESTRICT;` | — |
| `ALTER SEQUENCE t OWNER TO r;` | sql parser error: Expected: one of VIEW or MATERIALIZED VIEW or TYPE or COLLATION or TABLE or INDEX or FUNCTION or AGGREGATE or ROLE or POLICY or TRIGGER or CONNECTOR or ICEBERG or FOREIGN TABLE or SCHEMA or USER or OPERATOR, found: SEQUENCE at Line: 1, Column: 7 |
| `ALTER SEQUENCE t OWNER TO CURRENT_ROLE;` | sql parser error: Expected: one of VIEW or MATERIALIZED VIEW or TYPE or COLLATION or TABLE or INDEX or FUNCTION or AGGREGATE or ROLE or POLICY or TRIGGER or CONNECTOR or ICEBERG or FOREIGN TABLE or SCHEMA or USER or OPERATOR, found: SEQUENCE at Line: 1, Column: 7 |
| `ALTER SEQUENCE t OWNER TO CURRENT_USER;` | sql parser error: Expected: one of VIEW or MATERIALIZED VIEW or TYPE or COLLATION or TABLE or INDEX or FUNCTION or AGGREGATE or ROLE or POLICY or TRIGGER or CONNECTOR or ICEBERG or FOREIGN TABLE or SCHEMA or USER or OPERATOR, found: SEQUENCE at Line: 1, Column: 7 |
| `ALTER SEQUENCE t OWNER TO SESSION_USER;` | sql parser error: Expected: one of VIEW or MATERIALIZED VIEW or TYPE or COLLATION or TABLE or INDEX or FUNCTION or AGGREGATE or ROLE or POLICY or TRIGGER or CONNECTOR or ICEBERG or FOREIGN TABLE or SCHEMA or USER or OPERATOR, found: SEQUENCE at Line: 1, Column: 7 |
| `ALTER SEQUENCE t RENAME TO u;` | sql parser error: Expected: one of VIEW or MATERIALIZED VIEW or TYPE or COLLATION or TABLE or INDEX or FUNCTION or AGGREGATE or ROLE or POLICY or TRIGGER or CONNECTOR or ICEBERG or FOREIGN TABLE or SCHEMA or USER or OPERATOR, found: SEQUENCE at Line: 1, Column: 7 |
| `ALTER SEQUENCE t SET SCHEMA s;` | sql parser error: Expected: one of VIEW or MATERIALIZED VIEW or TYPE or COLLATION or TABLE or INDEX or FUNCTION or AGGREGATE or ROLE or POLICY or TRIGGER or CONNECTOR or ICEBERG or FOREIGN TABLE or SCHEMA or USER or OPERATOR, found: SEQUENCE at Line: 1, Column: 7 |
| `DROP FUNCTION t;` | — |
| `DROP FUNCTION IF EXISTS t, u CASCADE;` | — |
| `DROP FUNCTION t RESTRICT;` | — |
| `DROP FUNCTION t(), u(IN x int, OUT y text), v(VARIADIC int[]) CASCADE;` | — |
| `ALTER FUNCTION t OWNER TO r;` | — |
| `ALTER FUNCTION t OWNER TO CURRENT_ROLE;` | — |
| `ALTER FUNCTION t OWNER TO CURRENT_USER;` | — |
| `ALTER FUNCTION t OWNER TO SESSION_USER;` | — |
| `ALTER FUNCTION t RENAME TO u;` | — |
| `ALTER FUNCTION t SET SCHEMA s;` | — |
| `CREATE TYPE t;` | — |
| `CREATE TYPE t AS ();` | — |
| `CREATE TYPE t AS (a text COLLATE "C", b int);` | — |
| `CREATE TYPE t AS ENUM ();` | — |
| `CREATE TYPE t AS ENUM ('a', 'b');` | — |
| `CREATE TYPE t AS RANGE (SUBTYPE=int);` | — |
| `CREATE TYPE t AS RANGE (SUBTYPE=text,SUBTYPE_OPCLASS=text_ops,COLLATION="C",CANONICAL=f,SUBTYPE_DIFF=g,MULTIRANGE_TYPE_NAME=m);` | — |
| `CREATE TYPE t (INPUT=f, OUTPUT=g);` | — |
| `CREATE TYPE t (INPUT=f, OUTPUT=g, RECEIVE=r, SEND=s, TYPMOD_IN=i, TYPMOD_OUT=o, ANALYZE=a, SUBSCRIPT=b, INTERNALLENGTH=4, PASSEDBYVALUE, ALIGNMENT=int4, STORAGE=plain, LIKE=int4, CATEGORY='U', PREFERRED=true, DEFAULT='x', ELEMENT=int4, DELIMITER=',', COLLATABLE=false);` | — |
| `CREATE TYPE t (INPUT=f, OUTPUT=g, INTERNALLENGTH=VARIABLE);` | — |
| `ALTER TYPE t RENAME ATTRIBUTE a TO b CASCADE;` | sql parser error: Expected: {RENAME TO \| { RENAME \| ADD } VALUE}, found: RENAME at Line: 1, Column: 14 |
| `ALTER TYPE t ADD ATTRIBUTE a text COLLATE "C" RESTRICT;` | sql parser error: Expected: {RENAME TO \| { RENAME \| ADD } VALUE}, found: ADD at Line: 1, Column: 14 |
| `ALTER TYPE t DROP ATTRIBUTE IF EXISTS b CASCADE;` | sql parser error: Expected: {RENAME TO \| { RENAME \| ADD } VALUE}, found: DROP at Line: 1, Column: 14 |
| `ALTER TYPE t ALTER ATTRIBUTE a SET DATA TYPE text COLLATE "C" CASCADE;` | sql parser error: Expected: {RENAME TO \| { RENAME \| ADD } VALUE}, found: ALTER at Line: 1, Column: 14 |
| `ALTER TYPE t ALTER ATTRIBUTE b TYPE int;` | sql parser error: Expected: {RENAME TO \| { RENAME \| ADD } VALUE}, found: ALTER at Line: 1, Column: 14 |
| `ALTER TYPE t ADD ATTRIBUTE a int, DROP ATTRIBUTE b;` | sql parser error: Expected: {RENAME TO \| { RENAME \| ADD } VALUE}, found: ADD at Line: 1, Column: 14 |
| `ALTER TYPE t ADD VALUE 'a';` | — |
| `ALTER TYPE t ADD VALUE IF NOT EXISTS 'a' BEFORE 'b';` | — |
| `ALTER TYPE t ADD VALUE 'a' AFTER 'b';` | — |
| `ALTER TYPE t RENAME VALUE 'a' TO 'b';` | — |
| `ALTER TYPE t SET (RECEIVE=r,SEND=s,TYPMOD_IN=i,TYPMOD_OUT=o,ANALYZE=a,SUBSCRIPT=b,STORAGE=extended);` | sql parser error: Expected: {RENAME TO \| { RENAME \| ADD } VALUE}, found: SET at Line: 1, Column: 14 |
| `ALTER TYPE t SET (RECEIVE=NONE);` | sql parser error: Expected: {RENAME TO \| { RENAME \| ADD } VALUE}, found: SET at Line: 1, Column: 14 |
| `CREATE DOMAIN t int;` | sql parser error: Expected: AS, found: int at Line: 1, Column: 17 |
| `CREATE DOMAIN t AS text COLLATE "C" DEFAULT 'x' CONSTRAINT c NOT NULL CHECK (VALUE <> '');` | sql parser error: Expected: PRIMARY, UNIQUE, FOREIGN, CHECK, or EXCLUDE, found: NOT at Line: 1, Column: 62 |
| `CREATE DOMAIN t AS int NULL;` | Expected statement delimiter, found NULL |
| `ALTER DOMAIN t SET DEFAULT 1;` | sql parser error: Expected: one of VIEW or MATERIALIZED VIEW or TYPE or COLLATION or TABLE or INDEX or FUNCTION or AGGREGATE or ROLE or POLICY or TRIGGER or CONNECTOR or ICEBERG or FOREIGN TABLE or SCHEMA or USER or OPERATOR, found: DOMAIN at Line: 1, Column: 7 |
| `ALTER DOMAIN t DROP DEFAULT;` | sql parser error: Expected: one of VIEW or MATERIALIZED VIEW or TYPE or COLLATION or TABLE or INDEX or FUNCTION or AGGREGATE or ROLE or POLICY or TRIGGER or CONNECTOR or ICEBERG or FOREIGN TABLE or SCHEMA or USER or OPERATOR, found: DOMAIN at Line: 1, Column: 7 |
| `ALTER DOMAIN t SET NOT NULL;` | sql parser error: Expected: one of VIEW or MATERIALIZED VIEW or TYPE or COLLATION or TABLE or INDEX or FUNCTION or AGGREGATE or ROLE or POLICY or TRIGGER or CONNECTOR or ICEBERG or FOREIGN TABLE or SCHEMA or USER or OPERATOR, found: DOMAIN at Line: 1, Column: 7 |
| `ALTER DOMAIN t DROP NOT NULL;` | sql parser error: Expected: one of VIEW or MATERIALIZED VIEW or TYPE or COLLATION or TABLE or INDEX or FUNCTION or AGGREGATE or ROLE or POLICY or TRIGGER or CONNECTOR or ICEBERG or FOREIGN TABLE or SCHEMA or USER or OPERATOR, found: DOMAIN at Line: 1, Column: 7 |
| `ALTER DOMAIN t ADD CONSTRAINT c CHECK (VALUE>0) NOT VALID;` | sql parser error: Expected: one of VIEW or MATERIALIZED VIEW or TYPE or COLLATION or TABLE or INDEX or FUNCTION or AGGREGATE or ROLE or POLICY or TRIGGER or CONNECTOR or ICEBERG or FOREIGN TABLE or SCHEMA or USER or OPERATOR, found: DOMAIN at Line: 1, Column: 7 |
| `ALTER DOMAIN t ADD NOT NULL;` | sql parser error: Expected: one of VIEW or MATERIALIZED VIEW or TYPE or COLLATION or TABLE or INDEX or FUNCTION or AGGREGATE or ROLE or POLICY or TRIGGER or CONNECTOR or ICEBERG or FOREIGN TABLE or SCHEMA or USER or OPERATOR, found: DOMAIN at Line: 1, Column: 7 |
| `ALTER DOMAIN t DROP CONSTRAINT IF EXISTS c RESTRICT;` | sql parser error: Expected: one of VIEW or MATERIALIZED VIEW or TYPE or COLLATION or TABLE or INDEX or FUNCTION or AGGREGATE or ROLE or POLICY or TRIGGER or CONNECTOR or ICEBERG or FOREIGN TABLE or SCHEMA or USER or OPERATOR, found: DOMAIN at Line: 1, Column: 7 |
| `ALTER DOMAIN t DROP CONSTRAINT c CASCADE;` | sql parser error: Expected: one of VIEW or MATERIALIZED VIEW or TYPE or COLLATION or TABLE or INDEX or FUNCTION or AGGREGATE or ROLE or POLICY or TRIGGER or CONNECTOR or ICEBERG or FOREIGN TABLE or SCHEMA or USER or OPERATOR, found: DOMAIN at Line: 1, Column: 7 |
| `ALTER DOMAIN t RENAME CONSTRAINT c TO d;` | sql parser error: Expected: one of VIEW or MATERIALIZED VIEW or TYPE or COLLATION or TABLE or INDEX or FUNCTION or AGGREGATE or ROLE or POLICY or TRIGGER or CONNECTOR or ICEBERG or FOREIGN TABLE or SCHEMA or USER or OPERATOR, found: DOMAIN at Line: 1, Column: 7 |
| `ALTER DOMAIN t VALIDATE CONSTRAINT c;` | sql parser error: Expected: one of VIEW or MATERIALIZED VIEW or TYPE or COLLATION or TABLE or INDEX or FUNCTION or AGGREGATE or ROLE or POLICY or TRIGGER or CONNECTOR or ICEBERG or FOREIGN TABLE or SCHEMA or USER or OPERATOR, found: DOMAIN at Line: 1, Column: 7 |
| `CREATE SEQUENCE t;` | — |
| `CREATE SEQUENCE IF NOT EXISTS t AS bigint INCREMENT BY 2 MINVALUE 1 MAXVALUE 99 CYCLE START WITH 3 CACHE 4 OWNED BY x.y;` | — |
| `CREATE SEQUENCE t INCREMENT 2 NO MINVALUE NO MAXVALUE NO CYCLE START 3 OWNED BY NONE;` | — |
| `ALTER SEQUENCE t CACHE 5;` | sql parser error: Expected: one of VIEW or MATERIALIZED VIEW or TYPE or COLLATION or TABLE or INDEX or FUNCTION or AGGREGATE or ROLE or POLICY or TRIGGER or CONNECTOR or ICEBERG or FOREIGN TABLE or SCHEMA or USER or OPERATOR, found: SEQUENCE at Line: 1, Column: 7 |
| `CREATE DOMAIN t AS int;` | — |
| `CREATE DOMAIN t AS int NOT NULL;` | Expected statement delimiter, found NOT |
| `CREATE DOMAIN t AS int CONSTRAINT c NULL;` | sql parser error: Expected: PRIMARY, UNIQUE, FOREIGN, CHECK, or EXCLUDE, found: NULL at Line: 1, Column: 37 |
| `CREATE DOMAIN t AS int CONSTRAINT c CHECK (VALUE>0);` | — |
| `CREATE DOMAIN t AS int CHECK (VALUE>0) CHECK (VALUE<10);` | — |
| `ALTER SEQUENCE IF EXISTS t AS bigint INCREMENT BY 2 MINVALUE 1 MAXVALUE 99 CYCLE START WITH 3 CACHE 4 OWNED BY x.y;` | sql parser error: Expected: one of VIEW or MATERIALIZED VIEW or TYPE or COLLATION or TABLE or INDEX or FUNCTION or AGGREGATE or ROLE or POLICY or TRIGGER or CONNECTOR or ICEBERG or FOREIGN TABLE or SCHEMA or USER or OPERATOR, found: SEQUENCE at Line: 1, Column: 7 |
| `ALTER SEQUENCE t INCREMENT 2 NO MINVALUE NO MAXVALUE NO CYCLE START 3 OWNED BY NONE;` | sql parser error: Expected: one of VIEW or MATERIALIZED VIEW or TYPE or COLLATION or TABLE or INDEX or FUNCTION or AGGREGATE or ROLE or POLICY or TRIGGER or CONNECTOR or ICEBERG or FOREIGN TABLE or SCHEMA or USER or OPERATOR, found: SEQUENCE at Line: 1, Column: 7 |
| `CREATE TEMP SEQUENCE t;` | — |
| `CREATE TEMPORARY SEQUENCE t;` | — |
| `CREATE UNLOGGED SEQUENCE t;` | sql parser error: Expected: an object type after CREATE, found: UNLOGGED at Line: 1, Column: 8 |
| `ALTER SEQUENCE IF EXISTS t RESTART;` | sql parser error: Expected: one of VIEW or MATERIALIZED VIEW or TYPE or COLLATION or TABLE or INDEX or FUNCTION or AGGREGATE or ROLE or POLICY or TRIGGER or CONNECTOR or ICEBERG or FOREIGN TABLE or SCHEMA or USER or OPERATOR, found: SEQUENCE at Line: 1, Column: 7 |
| `ALTER SEQUENCE IF EXISTS t RESTART 3;` | sql parser error: Expected: one of VIEW or MATERIALIZED VIEW or TYPE or COLLATION or TABLE or INDEX or FUNCTION or AGGREGATE or ROLE or POLICY or TRIGGER or CONNECTOR or ICEBERG or FOREIGN TABLE or SCHEMA or USER or OPERATOR, found: SEQUENCE at Line: 1, Column: 7 |
| `ALTER SEQUENCE IF EXISTS t RESTART WITH 3;` | sql parser error: Expected: one of VIEW or MATERIALIZED VIEW or TYPE or COLLATION or TABLE or INDEX or FUNCTION or AGGREGATE or ROLE or POLICY or TRIGGER or CONNECTOR or ICEBERG or FOREIGN TABLE or SCHEMA or USER or OPERATOR, found: SEQUENCE at Line: 1, Column: 7 |
| `ALTER SEQUENCE IF EXISTS t SET LOGGED;` | sql parser error: Expected: one of VIEW or MATERIALIZED VIEW or TYPE or COLLATION or TABLE or INDEX or FUNCTION or AGGREGATE or ROLE or POLICY or TRIGGER or CONNECTOR or ICEBERG or FOREIGN TABLE or SCHEMA or USER or OPERATOR, found: SEQUENCE at Line: 1, Column: 7 |
| `ALTER SEQUENCE IF EXISTS t SET UNLOGGED;` | sql parser error: Expected: one of VIEW or MATERIALIZED VIEW or TYPE or COLLATION or TABLE or INDEX or FUNCTION or AGGREGATE or ROLE or POLICY or TRIGGER or CONNECTOR or ICEBERG or FOREIGN TABLE or SCHEMA or USER or OPERATOR, found: SEQUENCE at Line: 1, Column: 7 |
| `ALTER SEQUENCE IF EXISTS t OWNER TO r;` | sql parser error: Expected: one of VIEW or MATERIALIZED VIEW or TYPE or COLLATION or TABLE or INDEX or FUNCTION or AGGREGATE or ROLE or POLICY or TRIGGER or CONNECTOR or ICEBERG or FOREIGN TABLE or SCHEMA or USER or OPERATOR, found: SEQUENCE at Line: 1, Column: 7 |
| `ALTER SEQUENCE IF EXISTS t RENAME TO u;` | sql parser error: Expected: one of VIEW or MATERIALIZED VIEW or TYPE or COLLATION or TABLE or INDEX or FUNCTION or AGGREGATE or ROLE or POLICY or TRIGGER or CONNECTOR or ICEBERG or FOREIGN TABLE or SCHEMA or USER or OPERATOR, found: SEQUENCE at Line: 1, Column: 7 |
| `ALTER SEQUENCE IF EXISTS t SET SCHEMA s;` | sql parser error: Expected: one of VIEW or MATERIALIZED VIEW or TYPE or COLLATION or TABLE or INDEX or FUNCTION or AGGREGATE or ROLE or POLICY or TRIGGER or CONNECTOR or ICEBERG or FOREIGN TABLE or SCHEMA or USER or OPERATOR, found: SEQUENCE at Line: 1, Column: 7 |
| `ALTER FUNCTION t(IN x int) CALLED ON NULL INPUT;` | — |
| `ALTER FUNCTION t(IN x int) RETURNS NULL ON NULL INPUT;` | — |
| `ALTER FUNCTION t(IN x int) STRICT;` | — |
| `ALTER FUNCTION t(IN x int) IMMUTABLE;` | — |
| `ALTER FUNCTION t(IN x int) STABLE;` | — |
| `ALTER FUNCTION t(IN x int) VOLATILE;` | — |
| `ALTER FUNCTION t(IN x int) LEAKPROOF;` | — |
| `ALTER FUNCTION t(IN x int) NOT LEAKPROOF;` | — |
| `ALTER FUNCTION t(IN x int) EXTERNAL SECURITY INVOKER;` | — |
| `ALTER FUNCTION t(IN x int) EXTERNAL SECURITY DEFINER;` | — |
| `ALTER FUNCTION t(IN x int) SECURITY INVOKER;` | — |
| `ALTER FUNCTION t(IN x int) SECURITY DEFINER;` | — |
| `ALTER FUNCTION t(IN x int) PARALLEL UNSAFE;` | — |
| `ALTER FUNCTION t(IN x int) PARALLEL RESTRICTED;` | — |
| `ALTER FUNCTION t(IN x int) PARALLEL SAFE;` | — |
| `ALTER FUNCTION t(IN x int) COST 1;` | — |
| `ALTER FUNCTION t(IN x int) SUPPORT f;` | — |
| `ALTER FUNCTION t(IN x int) SET work_mem TO '1MB';` | — |
| `ALTER FUNCTION t(IN x int) SET work_mem = '1MB';` | — |
| `ALTER FUNCTION t(IN x int) SET work_mem FROM CURRENT;` | — |
| `ALTER FUNCTION t(IN x int) ROWS 10;` | — |
| `ALTER FUNCTION t(IN x int) SET work_mem TO DEFAULT;` | — |
| `ALTER FUNCTION t(IN x int) RESET work_mem;` | — |
| `ALTER FUNCTION t(IN x int) RESET ALL;` | — |
| `ALTER FUNCTION t(IN x int) STRICT STABLE RESTRICT;` | — |
| `ALTER FUNCTION t(IN x int) DEPENDS ON EXTENSION e;` | — |
| `ALTER FUNCTION t(IN x int) NO DEPENDS ON EXTENSION e;` | — |
| `ALTER FUNCTION t(IN x int) RENAME TO u;` | — |
| `ALTER FUNCTION t(IN x int) SET SCHEMA s;` | — |
| `ALTER FUNCTION t(IN x int) OWNER TO r;` | — |
| `CREATE FUNCTION t() RETURNS int LANGUAGE sql CALLED ON NULL INPUT AS $$ SELECT 1 $$;` | — |
| `CREATE FUNCTION t() RETURNS int LANGUAGE sql RETURNS NULL ON NULL INPUT AS $$ SELECT 1 $$;` | — |
| `CREATE FUNCTION t() RETURNS int LANGUAGE sql STRICT AS $$ SELECT 1 $$;` | — |
| `CREATE FUNCTION t() RETURNS int LANGUAGE sql IMMUTABLE AS $$ SELECT 1 $$;` | — |
| `CREATE FUNCTION t() RETURNS int LANGUAGE sql STABLE AS $$ SELECT 1 $$;` | — |
| `CREATE FUNCTION t() RETURNS int LANGUAGE sql VOLATILE AS $$ SELECT 1 $$;` | — |
| `CREATE FUNCTION t() RETURNS int LANGUAGE sql LEAKPROOF AS $$ SELECT 1 $$;` | Expected statement delimiter, found LEAKPROOF |
| `CREATE FUNCTION t() RETURNS int LANGUAGE sql NOT LEAKPROOF AS $$ SELECT 1 $$;` | Expected statement delimiter, found NOT |
| `CREATE FUNCTION t() RETURNS int LANGUAGE sql EXTERNAL SECURITY INVOKER AS $$ SELECT 1 $$;` | Expected statement delimiter, found EXTERNAL |
| `CREATE FUNCTION t() RETURNS int LANGUAGE sql EXTERNAL SECURITY DEFINER AS $$ SELECT 1 $$;` | Expected statement delimiter, found EXTERNAL |
| `CREATE FUNCTION t() RETURNS int LANGUAGE sql SECURITY INVOKER AS $$ SELECT 1 $$;` | — |
| `CREATE FUNCTION t() RETURNS int LANGUAGE sql SECURITY DEFINER AS $$ SELECT 1 $$;` | — |
| `CREATE FUNCTION t() RETURNS int LANGUAGE sql PARALLEL UNSAFE AS $$ SELECT 1 $$;` | — |
| `CREATE FUNCTION t() RETURNS int LANGUAGE sql PARALLEL RESTRICTED AS $$ SELECT 1 $$;` | — |
| `CREATE FUNCTION t() RETURNS int LANGUAGE sql PARALLEL SAFE AS $$ SELECT 1 $$;` | — |
| `CREATE FUNCTION t() RETURNS int LANGUAGE sql COST 1 AS $$ SELECT 1 $$;` | Expected statement delimiter, found COST |
| `CREATE FUNCTION t() RETURNS int LANGUAGE sql SUPPORT f AS $$ SELECT 1 $$;` | Expected statement delimiter, found SUPPORT |
| `CREATE FUNCTION t() RETURNS int LANGUAGE sql SET work_mem TO '1MB' AS $$ SELECT 1 $$;` | — |
| `CREATE FUNCTION t() RETURNS int LANGUAGE sql SET work_mem = '1MB' AS $$ SELECT 1 $$;` | — |
| `CREATE FUNCTION t() RETURNS int LANGUAGE sql SET work_mem FROM CURRENT AS $$ SELECT 1 $$;` | — |
| `CREATE FUNCTION t() RETURNS SETOF int ROWS 10 LANGUAGE sql AS 'SELECT 1';` | Expected statement delimiter, found ROWS |
| `CREATE FUNCTION t() RETURNS TABLE (a int,b int) LANGUAGE sql BEGIN ATOMIC SELECT 1,2; END;` | — |
| `CREATE FUNCTION t() RETURNS int LANGUAGE sql RETURN 1;` | — |
| `CREATE FUNCTION t() RETURNS int LANGUAGE c AS 'obj','sym';` | — |
| `CREATE FUNCTION t() RETURNS int LANGUAGE c WINDOW AS 'obj';` | Expected statement delimiter, found WINDOW |
| `CREATE FUNCTION t() RETURNS int LANGUAGE plpython3u TRANSFORM FOR TYPE int, FOR TYPE text AS 'pass';` | Expected statement delimiter, found TRANSFORM |
| `CREATE OR REPLACE FUNCTION t(IN x int DEFAULT 1, INOUT y int = 2) LANGUAGE sql AS 'SELECT 1';` | — |
| `CREATE OR REPLACE FUNCTION t(OUT a int) LANGUAGE sql AS 'SELECT 1';` | — |
| `CREATE OR REPLACE FUNCTION t(VARIADIC a int[]) RETURNS int LANGUAGE sql AS 'SELECT 1';` | — |
| `CREATE VIEW v AS SELECT 1 AS id` | — |
| `CREATE OR REPLACE VIEW v (id) AS SELECT 1` | — |
| `CREATE TEMP VIEW v AS SELECT 1` | — |
| `CREATE TEMPORARY VIEW v AS SELECT 1` | — |
| `CREATE RECURSIVE VIEW v (n) AS SELECT 1 UNION ALL SELECT n + 1 FROM v WHERE n < 3` | — |
| `CREATE VIEW v WITH (security_barrier = true, security_invoker = true, check_option = 'local') AS SELECT 1 AS id WITH LOCAL CHECK OPTION` | Expected statement delimiter, found WITH |
| `CREATE VIEW v WITH (check_option = 'cascaded') AS SELECT 1 AS id WITH CASCADED CHECK OPTION` | Expected statement delimiter, found WITH |
| `CREATE MATERIALIZED VIEW mv AS SELECT 1 AS id` | — |
| `CREATE MATERIALIZED VIEW IF NOT EXISTS s.mv (id) USING heap WITH (fillfactor = 80) TABLESPACE pg_default AS SELECT 1 WITH NO DATA` | sql parser error: Expected: AS, found: USING at Line: 1, Column: 50 |
| `CREATE MATERIALIZED VIEW mv2 AS SELECT 1 WITH DATA` | Expected statement delimiter, found WITH |
| `ALTER VIEW IF EXISTS v ALTER COLUMN id SET DEFAULT 1` | — |
| `ALTER VIEW v ALTER id DROP DEFAULT` | — |
| `ALTER VIEW v OWNER TO CURRENT_ROLE` | — |
| `ALTER VIEW v RENAME COLUMN id TO new_id` | — |
| `ALTER VIEW v RENAME TO v2` | — |
| `ALTER VIEW v SET SCHEMA s` | — |
| `ALTER VIEW v SET (security_barrier = true)` | — |
| `ALTER VIEW v RESET (security_barrier)` | — |
| `DROP VIEW IF EXISTS s.v, v2 CASCADE` | — |
| `DROP VIEW v RESTRICT` | — |
| `ALTER MATERIALIZED VIEW IF EXISTS mv ALTER COLUMN id SET STATISTICS 100` | sql parser error: Expected: SET DEFAULT or DROP DEFAULT after ALTER COLUMN, found: SET at Line: 1, Column: 54 |
| `ALTER MATERIALIZED VIEW mv ALTER id SET (n_distinct = 10)` | sql parser error: Expected: SET DEFAULT or DROP DEFAULT after ALTER COLUMN, found: SET at Line: 1, Column: 37 |
| `ALTER MATERIALIZED VIEW mv ALTER COLUMN id RESET (n_distinct)` | sql parser error: Expected: SET DEFAULT or DROP DEFAULT after ALTER COLUMN, found: RESET at Line: 1, Column: 44 |
| `ALTER MATERIALIZED VIEW mv ALTER COLUMN id SET STORAGE EXTENDED` | sql parser error: Expected: SET DEFAULT or DROP DEFAULT after ALTER COLUMN, found: SET at Line: 1, Column: 44 |
| `ALTER MATERIALIZED VIEW mv OWNER TO CURRENT_USER` | — |
| `ALTER MATERIALIZED VIEW mv RENAME COLUMN id TO key_id` | — |
| `ALTER MATERIALIZED VIEW mv RENAME TO mv2` | — |
| `ALTER MATERIALIZED VIEW mv SET SCHEMA s` | — |
| `ALTER MATERIALIZED VIEW mv DEPENDS ON EXTENSION ext` | sql parser error: Expected: AS, found: DEPENDS at Line: 1, Column: 28 |
| `ALTER MATERIALIZED VIEW mv NO DEPENDS ON EXTENSION ext` | sql parser error: Expected: AS, found: NO at Line: 1, Column: 28 |
| `ALTER MATERIALIZED VIEW ALL IN TABLESPACE oldspace OWNED BY alice, bob SET TABLESPACE newspace NOWAIT` | sql parser error: Expected: AS, found: IN at Line: 1, Column: 29 |
| `DROP MATERIALIZED VIEW IF EXISTS s.mv, mv2 CASCADE` | — |
| `DROP MATERIALIZED VIEW mv RESTRICT` | — |
| `CREATE TRIGGER t BEFORE INSERT OR UPDATE OF a, b ON s.items FOR EACH ROW WHEN (NEW.a > 0) EXECUTE FUNCTION s.audit(1, 'x')` | — |
| `CREATE OR REPLACE CONSTRAINT TRIGGER t AFTER UPDATE ON items DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE PROCEDURE audit()` | — |
| `CREATE TRIGGER t AFTER TRUNCATE ON items FOR EACH STATEMENT EXECUTE FUNCTION audit()` | — |
| `CREATE TRIGGER t INSTEAD OF INSERT OR UPDATE OR DELETE ON v FOR EACH ROW EXECUTE FUNCTION audit()` | — |
| `CREATE TRIGGER t AFTER INSERT ON items REFERENCING OLD TABLE AS old_rows NEW TABLE AS new_rows FOR EACH STATEMENT EXECUTE FUNCTION audit()` | — |
| `CREATE TRIGGER t BEFORE INSERT ON items FOR EACH ROW EXECUTE FUNCTION audit()` | — |
| `CREATE TRIGGER t AFTER UPDATE ON items FOR EACH ROW WHEN (NEW.id IS DISTINCT FROM OLD.id) EXECUTE FUNCTION audit(1)` | — |
| `ALTER TRIGGER t ON items RENAME TO t2` | — |
| `ALTER TRIGGER t ON items DEPENDS ON EXTENSION ext` | — |
| `ALTER TRIGGER t ON items NO DEPENDS ON EXTENSION ext` | — |
| `DROP TRIGGER IF EXISTS t ON s.items CASCADE` | — |
| `DROP TRIGGER t ON items RESTRICT` | — |
| `CREATE POLICY p ON items` | — |
| `CREATE POLICY p ON items AS PERMISSIVE FOR ALL TO PUBLIC USING (true) WITH CHECK (id > 0)` | — |
| `CREATE POLICY p ON items AS RESTRICTIVE FOR SELECT TO alice, CURRENT_USER USING (active)` | — |
| `CREATE POLICY p ON items FOR INSERT TO role_a WITH CHECK (id > 0)` | — |
| `CREATE POLICY p ON items FOR UPDATE USING (owner = CURRENT_USER) WITH CHECK (active)` | — |
| `CREATE POLICY p ON items FOR DELETE USING (can_delete())` | — |
| `ALTER POLICY p ON items RENAME TO p2` | — |
| `ALTER POLICY p ON items TO alice, PUBLIC USING (active) WITH CHECK (id > 0)` | — |
| `ALTER POLICY p ON items USING (true)` | — |
| `ALTER POLICY p ON items WITH CHECK (true)` | — |
| `DROP POLICY IF EXISTS p ON s.items CASCADE` | Missing drop fact |
| `DROP POLICY p ON items RESTRICT` | Missing drop fact |
| `GRANT SELECT, INSERT (id), UPDATE (name), REFERENCES (id) ON TABLE s.items, v TO alice, PUBLIC WITH GRANT OPTION GRANTED BY owner` | — |
| `GRANT ALL PRIVILEGES ON ALL TABLES IN SCHEMA s TO role_a WITH GRANT OPTION` | — |
| `GRANT SELECT ON ALL TABLES IN SCHEMA s TO role_a` | — |
| `GRANT USAGE, SELECT, UPDATE ON SEQUENCE s.seq TO alice` | — |
| `GRANT EXECUTE ON FUNCTION s.f(integer) TO alice WITH GRANT OPTION` | — |
| `GRANT CREATE ON SCHEMA s TO alice` | — |
| `GRANT CREATE, CONNECT, TEMPORARY ON DATABASE db TO alice` | — |
| `GRANT SELECT ON ALL TABLES IN SCHEMA s TO alice` | — |
| `GRANT ALL PRIVILEGES (id, name) ON TABLE s.items TO alice` | sql parser error: Expected: TO, found: ( at Line: 1, Column: 22 |
| `GRANT ALL PRIVILEGES ON DATABASE db TO alice` | — |
| `GRANT USAGE ON DOMAIN s.d TO alice` | sql parser error: Expected: TO, found: s at Line: 1, Column: 23 |
| `GRANT USAGE ON FOREIGN DATA WRAPPER fdw TO alice` | sql parser error: Expected: TO, found: DATA at Line: 1, Column: 24 |
| `GRANT USAGE ON FOREIGN SERVER server TO alice` | sql parser error: Expected: TO, found: SERVER at Line: 1, Column: 24 |
| `GRANT EXECUTE ON PROCEDURE s.p(integer) TO alice` | — |
| `GRANT ALL PRIVILEGES ON ROUTINE s.f(integer) TO alice` | — |
| `GRANT EXECUTE ON ALL FUNCTIONS IN SCHEMA s TO alice` | — |
| `GRANT ALL PRIVILEGES ON ALL PROCEDURES IN SCHEMA s TO alice` | — |
| `GRANT ALL PRIVILEGES ON ALL ROUTINES IN SCHEMA s TO alice` | — |
| `GRANT USAGE ON LANGUAGE plpgsql TO alice` | sql parser error: Expected: TO, found: plpgsql at Line: 1, Column: 25 |
| `GRANT SELECT, UPDATE ON LARGE OBJECT 12345 TO alice` | sql parser error: Expected: TO, found: OBJECT at Line: 1, Column: 31 |
| `GRANT SET, ALTER SYSTEM ON PARAMETER work_mem TO alice` | sql parser error: Expected: a privilege keyword, found: SET at Line: 1, Column: 7 |
| `GRANT CREATE, USAGE ON SCHEMA s, s2 TO alice` | — |
| `GRANT CREATE ON TABLESPACE fastspace TO alice` | sql parser error: Expected: TO, found: fastspace at Line: 1, Column: 28 |
| `GRANT USAGE ON TYPE s.my_type TO alice` | sql parser error: Expected: TO, found: s at Line: 1, Column: 21 |
| `GRANT SELECT ON TABLE s.items TO CURRENT_ROLE` | — |
| `GRANT SELECT ON TABLE s.items TO CURRENT_USER` | — |
| `GRANT SELECT ON TABLE s.items TO SESSION_USER` | — |
| `GRANT SELECT ON TABLE s.items TO GROUP readers` | — |
| `GRANT admins TO joe` | — |
| `GRANT admins TO joe WITH ADMIN OPTION` | — |
| `GRANT admins TO joe WITH INHERIT FALSE` | — |
| `GRANT admins TO joe WITH SET OPTION` | — |
| `GRANT role_a, role_b TO alice WITH ADMIN OPTION GRANTED BY owner` | — |
| `GRANT role_a TO alice WITH ADMIN TRUE, INHERIT FALSE, SET TRUE` | — |
