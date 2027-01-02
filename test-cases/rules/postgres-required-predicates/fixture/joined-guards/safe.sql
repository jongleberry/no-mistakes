SELECT b.id FROM loans l LEFT JOIN books b ON b.id = l.book
WHERE (l.kind IN ('print', 'audio') AND EXISTS (
  SELECT 1 FROM books x WHERE x.id = l.book
    AND x.withdrawn IS NULL AND x.replaced_by IS NULL
)) OR l.kind IN ('map', 'game');
