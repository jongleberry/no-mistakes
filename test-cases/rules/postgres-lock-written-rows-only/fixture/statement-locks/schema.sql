CREATE FUNCTION lock_from_trigger() RETURNS trigger LANGUAGE plpgsql AS $body$
BEGIN
  SELECT id INTO NEW.parent_id FROM links WHERE id = NEW.id FOR UPDATE;
  EXECUTE 'SELECT id FROM links WHERE id = 1 FOR SHARE';
  RETURN NEW;
END;
$body$;

CREATE FUNCTION lock_from_worker() RETURNS void LANGUAGE plpgsql AS $body$
BEGIN
  PERFORM id FROM links WHERE id = 1 FOR SHARE;
END;
$body$;

DO $outer$
BEGIN
  EXECUTE $definition$
    CREATE FUNCTION another_trigger() RETURNS trigger LANGUAGE plpgsql AS $body$
    BEGIN
      SELECT id INTO NEW.parent_id FROM links WHERE id = 2 FOR UPDATE;
      RETURN NEW;
    END;
    $body$;
  $definition$;
END;
$outer$;
