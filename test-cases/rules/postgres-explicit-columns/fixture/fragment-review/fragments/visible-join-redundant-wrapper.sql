SELECT 1 FROM entries AS j
WHERE EXISTS (
  SELECT 1
  FROM (((narrow_tags a JOIN narrow_tags b ON true)) AS j
        CROSS JOIN narrow_tags c)
  WHERE ROW(j.*) IS NOT NULL
) AND
