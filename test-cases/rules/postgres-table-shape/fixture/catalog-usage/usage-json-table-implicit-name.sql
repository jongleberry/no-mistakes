SELECT 1 FROM targets AS json_table
WHERE EXISTS (
  SELECT json_table.*
  FROM JSON_TABLE('[1]', '$[*]' COLUMNS (n int PATH '$'))
);
