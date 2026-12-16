BEGIN;
DROP TABLE public.child;
CREATE TABLE child(flag integer);
ALTER TABLE public.old_parent ADD COLUMN flag boolean;
SELECT count(flag) FROM public.child;
ROLLBACK;

BEGIN;
SET LOCAL search_path = public;
DROP TABLE public.child;
CREATE TABLE child(flag integer);
ALTER TABLE public.old_parent ADD COLUMN flag boolean;
SELECT count(flag) FROM public.child;
ROLLBACK;

BEGIN;
SET LOCAL search_path = other, public;
CREATE TABLE child(flag integer);
ALTER TABLE public.old_parent ADD COLUMN flag boolean;
SELECT count(flag) FROM public.child;
ROLLBACK;
