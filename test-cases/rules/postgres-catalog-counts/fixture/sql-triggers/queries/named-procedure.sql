CREATE PROCEDURE bad_write()
AS $proc$
BEGIN
  FROBULATE jobs;
END
$proc$
LANGUAGE plpgsql;
