SELECT 1 FROM entries j
WHERE EXISTS (
  SELECT 1 FROM (
    narrow_tags s JOIN narrow_tags n ON (1, '') IN (SELECT j.*)
  ) j
) AND
