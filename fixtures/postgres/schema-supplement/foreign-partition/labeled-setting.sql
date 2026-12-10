DO $migration$
BEGIN
  <<perform>> BEGIN
    SET LOCAL work_mem = '16MB';
  END perform;
END
$migration$;
