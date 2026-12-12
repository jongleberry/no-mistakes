DO $migration$
BEGIN
  <<perform>> BEGIN
    SET LOCAL work_mem = '16MB';
  END perform;
END
$migration$;

CREATE FUNCTION configure_work() RETURNS void LANGUAGE plpgsql AS $routine$
<<settings>> BEGIN
  SET LOCAL work_mem = '16MB';
END settings
$routine$;

CREATE PROCEDURE configure_batch() LANGUAGE plpgsql AS $routine$
<<settings>> BEGIN
  SET LOCAL work_mem = '16MB';
END settings
$routine$;

CREATE TABLE items (work_mem integer);

CREATE FUNCTION update_work() RETURNS void LANGUAGE plpgsql AS $routine$
BEGIN
  NULL;
  UPDATE items SET work_mem = 1;
  <<configure>> BEGIN
    SET LOCAL work_mem = '16MB';
  END configure;
END
$routine$;

DO $migration$
BEGIN
  FOR update IN 1..2 LOOP
    SET LOCAL work_mem = '16MB';
  END LOOP;
END
$migration$;

DO $migration$
DECLARE
  work_mem integer;
BEGIN
  <<configure>>
  DECLARE set work_mem%TYPE;
  BEGIN
    SET LOCAL work_mem = '16MB';
  END configure;
END
$migration$;

DO $migration$
DECLARE
  work_mem integer;
BEGIN
  <<configure>>
  DECLARE unused_value integer;
    set work_mem%TYPE;
  BEGIN
    SET LOCAL work_mem = '16MB';
  END configure;
END
$migration$;

DO $migration$
<<configure>> DECLARE DECLARE BEGIN
  SET LOCAL work_mem = '16MB';
END configure
$migration$;

DO $migration$
DECLARE value integer;
DECLARE BEGIN
  SET LOCAL work_mem = '16MB';
END
$migration$;

DO $migration$
BEGIN
  IF current_setting('application_name') = 'never' THEN
    NULL;
  ELSEIF EXISTS (SELECT 1) THEN
    <<guarded>> BEGIN
      SET LOCAL work_mem = '16MB';
    END guarded;
  END IF;
END
$migration$;

DO $migration$
DECLARE item record;
BEGIN
  <<configure>>
  FOR item IN SELECT 1 LOOP
    SET LOCAL work_mem = '16MB';
  END LOOP configure;
  <<allowed>>
  FOR item IN SELECT 2 LOOP
    SET LOCAL application_name = 'batch';
  END LOOP allowed;
END
$migration$;
