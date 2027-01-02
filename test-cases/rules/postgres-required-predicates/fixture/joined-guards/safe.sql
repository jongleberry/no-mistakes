SELECT b.id FROM loans l LEFT JOIN books b ON b.id = l.book
WHERE (l.kind IN ('print', 'audio') AND EXISTS (
  SELECT 1 FROM books x WHERE x.id = l.book
    AND x.withdrawn IS NULL AND x.replaced_by IS NULL
)) OR l.kind IN ('map', 'game');

-- An unrelated first test cannot hide either required test.
SELECT b.id FROM loans l LEFT JOIN books b ON b.id = l.book
WHERE EXISTS (SELECT 1 FROM books x WHERE x.id = l.book AND x.book IS NULL)
  AND EXISTS (SELECT 1 FROM books x WHERE x.id = l.book AND x.withdrawn IS NULL)
  AND EXISTS (SELECT 1 FROM books y WHERE l.book = y.id AND y.replaced_by IS NULL);

-- The direct test and the lookup constrain the same row.
SELECT b.id FROM loans l LEFT JOIN books b ON b.id = l.book
WHERE EXISTS (SELECT 1 FROM books x WHERE x.id = b.id AND x.withdrawn IS NULL)
  AND b.replaced_by IS NULL;

-- The optional test is weaker than the later mandatory one.
SELECT b.id FROM loans l LEFT JOIN books b ON b.id = l.book
WHERE (EXISTS (SELECT 1 FROM books x WHERE x.id = l.book AND x.withdrawn IS NULL) OR l.kind = 'print')
  AND EXISTS (SELECT 1 FROM books x WHERE x.id = l.book AND x.withdrawn IS NULL)
  AND EXISTS (SELECT 1 FROM books x WHERE x.id = l.book AND x.replaced_by IS NULL);

-- Both tests constrain matches on the nullable side.
SELECT b.id FROM loans l LEFT JOIN books b ON b.id = l.book
  AND EXISTS (SELECT 1 FROM books x WHERE x.id = b.id AND x.replaced_by IS NULL)
  AND EXISTS (SELECT 1 FROM books x WHERE x.id = b.id AND x.withdrawn IS NULL);

-- The primary key can appear on either side of another join equality.
SELECT b.id FROM loans l LEFT JOIN books b ON b.book = l.other AND b.id = l.book
WHERE EXISTS (SELECT 1 FROM books x WHERE x.id = b.id AND x.withdrawn IS NULL)
  AND b.replaced_by IS NULL;

SELECT b.id FROM loans l LEFT JOIN books b ON b.id = l.book AND b.book = l.other
WHERE EXISTS (SELECT 1 FROM books x WHERE x.id = b.id AND x.withdrawn IS NULL)
  AND b.replaced_by IS NULL;

-- Both equalities match the lookup, but only id is unique.
SELECT b.id FROM loans l LEFT JOIN books b ON b.id = l.book AND b.book = l.other
WHERE EXISTS (SELECT 1 FROM books x WHERE x.id = b.id AND x.book = b.book AND x.withdrawn IS NULL)
  AND b.replaced_by IS NULL;
