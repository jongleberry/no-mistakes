BEGIN;
ALTER TABLE public.base ALTER COLUMN active SET DEFAULT true;
SELECT COUNT(active) FROM public.base;
SELECT COUNT(active) FROM public.inherited;
ALTER TABLE public.base ALTER COLUMN other TYPE bigint;
SELECT COUNT(active) FROM public.base;
SELECT COUNT(active) FROM public.inherited;
ALTER TABLE public.base ALTER COLUMN active TYPE boolean;
SELECT COUNT(active) FROM public.base;
ALTER TABLE public.base ALTER COLUMN active DROP DEFAULT;
ALTER TABLE public.base ALTER COLUMN active TYPE integer USING active::integer;
SELECT COUNT(active) FROM public.base;
ROLLBACK;

BEGIN;
ALTER TABLE public.free INHERIT public.base;
ALTER TABLE public.base ALTER COLUMN active TYPE integer USING active::integer;
SELECT COUNT(active) FROM public.free;
ALTER TABLE public.free NO INHERIT public.base;
SELECT COUNT(active) FROM public.free;
ROLLBACK;
SELECT COUNT(active) FROM public.free;

BEGIN;
ALTER TABLE public.inherited NO INHERIT public.base;
ALTER TABLE public.base ALTER COLUMN active TYPE integer USING active::integer;
SELECT COUNT(active) FROM public.inherited;
ROLLBACK;

BEGIN;
ALTER TABLE public.events ATTACH PARTITION public.staging FOR VALUES FROM (10) TO (20);
ALTER TABLE public.events ALTER COLUMN active TYPE integer USING active::integer;
SELECT COUNT(active) FROM public.staging;
ROLLBACK;
SELECT COUNT(active) FROM public.staging;

BEGIN;
ALTER TABLE public.events DETACH PARTITION public.archive;
ALTER TABLE public.events ALTER COLUMN active TYPE integer USING active::integer;
SELECT COUNT(active) FROM public.archive;
ROLLBACK;

BEGIN;
ALTER TABLE public.base ALTER COLUMN active TYPE external_flag USING active::external_flag;
SELECT COUNT(active) FROM public.base;
ROLLBACK;

BEGIN;
ALTER TABLE public.free RENAME COLUMN other TO renamed;
ALTER TABLE public.free DROP COLUMN renamed;
ALTER TABLE public.free ADD COLUMN other integer;
ALTER TABLE public.free ADD COLUMN IF NOT EXISTS extra boolean;
SELECT COUNT(active) FROM public.free;
SAVEPOINT before_change;
ALTER TABLE public.free ALTER COLUMN active TYPE integer USING active::integer;
SELECT COUNT(active) FROM public.free;
ROLLBACK TO before_change;
SELECT COUNT(active) FROM public.free;
ROLLBACK;

CREATE TEMP TABLE base(active boolean, other integer);
BEGIN;
ALTER TABLE base ALTER COLUMN active TYPE integer USING active::integer;
ALTER TABLE base ALTER COLUMN other TYPE boolean USING other <> 0;
SELECT COUNT(active) FROM public.base;
SELECT COUNT(other) FROM public.base;
ROLLBACK;
DROP TABLE pg_temp.base;

BEGIN;
SET LOCAL search_path TO public;
ALTER TABLE public.free INHERIT public.base;
ALTER TABLE free NO INHERIT base;
ALTER TABLE public.base ALTER COLUMN active TYPE integer USING active::integer;
ALTER TABLE public.base ALTER COLUMN other TYPE boolean USING other <> 0;
SELECT COUNT(active) FROM public.free;
SELECT COUNT(other) FROM public.free;
ROLLBACK;

BEGIN;
ALTER TABLE public.base ALTER COLUMN active TYPE integer USING active::integer;
ALTER TABLE public.base RENAME TO changed;
SELECT COUNT(active) FROM public.inherited;
ROLLBACK;

BEGIN;
CREATE DOMAIN public.review_flag AS boolean;
ALTER TABLE public.free ALTER COLUMN active TYPE integer USING active::integer;
ALTER TABLE public.free ALTER COLUMN active TYPE public.review_flag USING (active <> 0)::public.review_flag;
SELECT COUNT(active) FROM public.free;
ALTER TABLE public.free ALTER COLUMN active TYPE integer USING active::boolean::integer;
SELECT COUNT(active) FROM public.free;
ROLLBACK;

BEGIN;
ALTER TABLE public.free ALTER COLUMN active TYPE integer USING active::integer;
ALTER TABLE public.free ADD COLUMN IF NOT EXISTS active boolean;
SELECT COUNT(active) FROM public.free;
ALTER TABLE public.free DROP COLUMN active;
ALTER TABLE public.free ADD COLUMN IF NOT EXISTS active boolean;
SELECT COUNT(active) FROM public.free;
ROLLBACK;

BEGIN;
ALTER TABLE public.free ALTER COLUMN active TYPE integer USING active::integer;
ALTER TABLE public.free RENAME COLUMN active TO old_active;
ALTER TABLE public.free ADD COLUMN IF NOT EXISTS active boolean;
SELECT COUNT(active) FROM public.free;
SELECT COUNT(old_active) FROM public.free;
ROLLBACK;

BEGIN;
ALTER TABLE public.free ALTER COLUMN active TYPE integer USING active::integer;
DROP TABLE public.free;
CREATE TABLE public.free (other integer);
ALTER TABLE public.free ADD COLUMN IF NOT EXISTS active boolean;
SELECT COUNT(active) FROM public.free;
ROLLBACK;

BEGIN;
ALTER TABLE public.free RENAME COLUMN active TO old_active;
ALTER TABLE public.free ADD COLUMN IF NOT EXISTS active integer;
SELECT COUNT(active) FROM public.free;
ROLLBACK;

BEGIN;
ALTER TABLE public.free ADD COLUMN IF NOT EXISTS fresh boolean;
ALTER TABLE public.free ADD COLUMN IF NOT EXISTS fresh integer;
SELECT COUNT(fresh) FROM public.free;
ALTER TABLE public.free ADD COLUMN IF NOT EXISTS n integer;
SELECT COUNT(n) FROM public.free;
ALTER TABLE public.free ADD COLUMN IF NOT EXISTS other boolean;
SELECT COUNT(other) FROM public.free;
ROLLBACK;

BEGIN;
ALTER TABLE public.free RENAME TO old_free;
ALTER TABLE public.base RENAME TO free;
ALTER TABLE public.free ADD COLUMN IF NOT EXISTS active integer;
SELECT COUNT(active) FROM public.free;
ALTER TABLE public.free ADD COLUMN IF NOT EXISTS other boolean;
SELECT COUNT(other) FROM public.free;
ROLLBACK;

BEGIN;
ALTER TABLE public.free INHERIT public.base;
ALTER TABLE public.base DROP COLUMN active;
ALTER TABLE public.free ADD COLUMN IF NOT EXISTS active integer;
SELECT COUNT(active) FROM public.free;
ROLLBACK;

BEGIN;
DROP TABLE public.free;
CREATE TABLE public.free (LIKE public.base);
ALTER TABLE public.free ADD COLUMN IF NOT EXISTS active integer;
SELECT COUNT(active) FROM public.free;
ROLLBACK;

BEGIN;
ALTER TABLE IF EXISTS free DROP COLUMN IF EXISTS other;
ALTER TABLE public.free ADD COLUMN IF NOT EXISTS other integer;
SELECT COUNT(other) FROM public.free;
ROLLBACK;

BEGIN;
DROP TABLE public.items;
ALTER TABLE public.old_items RENAME TO items;
ALTER TABLE public.items ADD COLUMN IF NOT EXISTS flag boolean;
SELECT COUNT(flag) FROM public.items;
ROLLBACK;

BEGIN;
DROP TABLE public.free;
CREATE TABLE public.free () INHERITS (public.base);
ALTER TABLE public.base DROP COLUMN active;
ALTER TABLE public.free ADD COLUMN IF NOT EXISTS active integer;
SELECT COUNT(active) FROM public.free;
ROLLBACK;

BEGIN;
DROP TABLE public.free;
CREATE TABLE public.free (LIKE public.base);
ALTER TABLE public.free ADD COLUMN IF NOT EXISTS other integer;
SELECT COUNT(other) FROM public.free;
ROLLBACK;

BEGIN;
ALTER TABLE public.base ALTER COLUMN other TYPE boolean USING other <> 0;
DROP TABLE public.free;
CREATE TABLE public.free (LIKE public.base);
ALTER TABLE public.free ADD COLUMN IF NOT EXISTS other integer;
SELECT COUNT(other) FROM public.free;
ROLLBACK;

BEGIN;
DROP TABLE public.free;
CREATE TABLE public.free (active boolean) INHERITS (public.base);
ALTER TABLE public.base DROP COLUMN active;
ALTER TABLE public.free ADD COLUMN IF NOT EXISTS active integer;
SELECT COUNT(active) FROM public.free;
ROLLBACK;

BEGIN;
DROP TABLE public.free;
CREATE TABLE public.free (LIKE public.unobserved);
ALTER TABLE public.free ADD COLUMN IF NOT EXISTS active integer;
SELECT COUNT(active) FROM public.free;
ROLLBACK;

BEGIN;
DROP TABLE public.free;
CREATE TABLE public.free (LIKE public.old_items) INHERITS (public.base);
ALTER TABLE public.free ADD COLUMN IF NOT EXISTS active integer;
SELECT COUNT(active) FROM public.free;
ROLLBACK;

BEGIN;
DROP TABLE public.free;
CREATE TABLE public.free (LIKE public.old_items, LIKE public.base);
ALTER TABLE public.free ADD COLUMN IF NOT EXISTS active integer;
SELECT COUNT(active) FROM public.free;
ROLLBACK;

BEGIN;
ALTER TABLE public.base ALTER COLUMN other TYPE boolean USING other <> 0;
DROP TABLE public.free;
CREATE TABLE public.free (LIKE public.inherited);
ALTER TABLE public.free ADD COLUMN IF NOT EXISTS other integer;
SELECT COUNT(other) FROM public.free;
ROLLBACK;

BEGIN;
ALTER TABLE public.base RENAME COLUMN active TO flag;
DROP TABLE public.items;
CREATE TABLE public.items (LIKE public.base);
ALTER TABLE public.items ADD COLUMN IF NOT EXISTS flag integer;
SELECT COUNT(flag) FROM public.items;
ROLLBACK;

BEGIN;
DROP TABLE public.free;
CREATE TABLE public.free (LIKE public.template);
ALTER TABLE public.free ADD COLUMN IF NOT EXISTS active integer;
SELECT COUNT(active) FROM public.free;
ROLLBACK;
