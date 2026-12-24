-- One arm drops the index, and the other one renames it.
DO $$
DECLARE
  found record;
  statement text;
BEGIN
  FOR found IN SELECT name, new_name, pages FROM index_sizes LOOP
    IF found.pages = 0 THEN
      statement := format('DROP INDEX %I', found.name);
    ELSE
      statement := format('ALTER INDEX %I RENAME TO %I', found.name, found.new_name);
    END IF;
    EXECUTE statement;
  END LOOP;
END $$;
