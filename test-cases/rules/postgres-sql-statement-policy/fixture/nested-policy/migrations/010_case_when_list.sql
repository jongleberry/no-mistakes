DO $body$
BEGIN
  CASE 1 WHEN 1, 2 THEN
    DROP TABLE protected;
  END CASE;
END
$body$;
