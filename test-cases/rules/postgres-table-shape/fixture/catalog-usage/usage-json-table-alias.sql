SELECT 1 FROM targets AS r
WHERE EXISTS (
  SELECT r.*
  FROM JSON_TABLE('[1]', '$[*]' COLUMNS (n int PATH '$')) AS r
);
