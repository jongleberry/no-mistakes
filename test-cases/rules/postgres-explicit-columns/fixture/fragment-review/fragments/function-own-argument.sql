SELECT 1 FROM entries AS generate_series
WHERE EXISTS (
  SELECT 1 FROM generate_series((SELECT generate_series.*), 2)
) AND
