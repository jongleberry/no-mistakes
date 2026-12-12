CREATE RULE notify_changes AS ON UPDATE TO parcels DO ALSO (
  NOTIFY changed;
  DROP SERVER nested_archive CASCADE;
  NOTIFY checked
);
; DROP SERVER old_archive CASCADE;
DO $$
BEGIN
  DROP SERVER temporary_archive CASCADE;
  RAISE EXCEPTION 'undo drop';
EXCEPTION
  WHEN raise_exception THEN NULL;
END
$$;
