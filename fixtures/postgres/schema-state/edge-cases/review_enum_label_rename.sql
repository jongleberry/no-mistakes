CREATE SCHEMA enum_labels;
CREATE TYPE public."Status" AS ENUM ('first', 'To''Do', 'last');
CREATE TYPE enum_labels."Status" AS ENUM ('internal', 'done');
CREATE TYPE public.conditional_labels AS ENUM ('pending');
CREATE TYPE enum_labels.conditional_labels AS ENUM ('pending');
CREATE TYPE public.unresolved_labels AS ENUM ('planned');
CREATE TYPE enum_labels.unresolved_labels AS ENUM ('planned');

ALTER TYPE public."Status" RENAME VALUE 'To''Do' TO 'In progress';
SET search_path TO enum_labels, public;
ALTER TYPE "Status" RENAME VALUE 'internal' TO 'Internal';

DO $$
BEGIN
  IF current_setting('app.ddl_enabled', true) = 'on' THEN
    EXECUTE 'ALTER TYPE conditional_labels RENAME VALUE ''pending'' TO ''active''';
  END IF;
END
$$;

SELECT pg_catalog.set_config('search_path', current_setting('search_path'), false);
ALTER TYPE unresolved_labels RENAME VALUE 'planned' TO 'running';
ALTER TYPE public."Status" RENAME VALUE 'last' TO 'complete';
