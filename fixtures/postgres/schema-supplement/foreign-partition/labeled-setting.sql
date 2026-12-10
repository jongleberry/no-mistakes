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
