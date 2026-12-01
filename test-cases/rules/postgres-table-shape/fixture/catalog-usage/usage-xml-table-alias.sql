SELECT 1 FROM targets AS r
WHERE EXISTS (
  SELECT r.*
  FROM XMLTABLE('/row' PASSING '<row n="1"/>'::xml COLUMNS n int PATH '@n') AS r
);
