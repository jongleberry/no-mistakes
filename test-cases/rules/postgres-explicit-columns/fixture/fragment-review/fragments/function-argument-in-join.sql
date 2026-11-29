SELECT 1 FROM entries AS generate_series
WHERE EXISTS (
  SELECT 1 FROM (
    narrow_tags r CROSS JOIN generate_series(
      (SELECT (ROW(generate_series.*) IS NOT NULL)::int), 2
    )
  )
) AND
