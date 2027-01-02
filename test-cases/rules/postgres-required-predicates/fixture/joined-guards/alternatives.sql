SELECT b.id FROM loans l LEFT JOIN books b ON b.id = l.book
WHERE (l.kind = 'print' AND EXISTS (
  SELECT 1 FROM books x WHERE x.id = l.book
    AND x.withdrawn IS NULL AND x.replaced_by IS NULL
)) OR (l.kind = 'map' AND EXISTS (
  SELECT 1 FROM maps m WHERE m.id = l.other
));
