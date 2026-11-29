SELECT 1 FROM entries AS j
WHERE EXISTS (
  SELECT 1
  FROM (((narrow_tags a JOIN narrow_tags b
          ON (SELECT ROW(j.*) IS NOT NULL))) AS j
        CROSS JOIN narrow_tags c)
) AND
