SELECT 1 FROM targets AS merged
WHERE EXISTS (
  SELECT merged.*
  FROM owners JOIN teams USING (id) AS merged
);
