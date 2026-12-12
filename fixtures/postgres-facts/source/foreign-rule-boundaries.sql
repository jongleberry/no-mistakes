CREATE RULE notify_changes AS ON UPDATE TO parcels DO ALSO (
  NOTIFY changed;
  DROP SERVER nested_archive CASCADE;
  NOTIFY checked
);
; DROP SERVER old_archive CASCADE;
