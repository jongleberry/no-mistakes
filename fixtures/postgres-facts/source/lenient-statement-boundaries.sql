CREATE OR REPLACE FUNCTION summarize_parcels() RETURNS integer LANGUAGE SQL
BEGIN /* body starts here */ ATOMIC
  SELECT CASE WHEN true THEN CASE WHEN false THEN 1 ELSE 2 END ELSE 3 END;
  SELECT 4 AS end;
  SELECT parcels.end FROM parcels;
END;
CREATE RULE audit_parcel AS ON UPDATE TO parcels DO ALSO (
  NOTIFY parcel_changed;
  NOTIFY parcel_checked
);
SELECT (;
UPDATE parcels SET slots[2].quantity = 5;
TRUNCATE parcels;
