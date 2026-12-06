CREATE SCHEMA enum_review;
CREATE TYPE public.status AS ENUM ('public');
CREATE TYPE enum_review.status AS ENUM ('managed');
CREATE TYPE public.maybe_dropped_status AS ENUM ('known');

DO $$
BEGIN
  IF current_setting('app.ddl_enabled', true) = 'on' THEN
    EXECUTE 'ALTER TYPE public.status ADD VALUE ''conditional''';
    EXECUTE 'DROP TYPE public.maybe_dropped_status CASCADE';
  END IF;
END
$$;
