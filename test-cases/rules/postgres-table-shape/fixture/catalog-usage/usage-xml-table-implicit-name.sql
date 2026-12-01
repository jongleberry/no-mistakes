SELECT 1 FROM targets AS xmltable
WHERE EXISTS (
  SELECT xmltable.*
  FROM XMLTABLE('/row' PASSING '<row n="1"/>'::xml COLUMNS n int PATH '@n')
);
