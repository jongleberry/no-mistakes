SELECT b.id FROM loans l LEFT JOIN books b ON b.id = l.book
WHERE EXISTS (SELECT 1 FROM books x WHERE x.id = b.id AND x.withdrawn IS NULL)
  AND EXISTS (SELECT 1 FROM books x WHERE x.id = b.id AND x.replaced_by IS NULL);
