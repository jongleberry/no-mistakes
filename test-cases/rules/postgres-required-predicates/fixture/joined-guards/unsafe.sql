-- No CHECK rules out a book on this arm.
SELECT b.id FROM requests r LEFT JOIN books b ON b.id = r.book
WHERE EXISTS (SELECT 1 FROM books x WHERE x.id = r.book AND x.withdrawn IS NULL AND x.replaced_by IS NULL)
   OR r.kind = 'map';

-- An unvalidated CHECK allows old rows to violate it.
SELECT b.id FROM drafts d LEFT JOIN books b ON b.id = d.book
WHERE EXISTS (SELECT 1 FROM books x WHERE x.id = d.book AND x.withdrawn IS NULL AND x.replaced_by IS NULL)
   OR d.kind = 'map';

-- A different key can find a live sibling.
SELECT b.id FROM loans l LEFT JOIN books b ON b.id = l.book
WHERE EXISTS (SELECT 1 FROM books x WHERE x.id = l.other AND x.withdrawn IS NULL AND x.replaced_by IS NULL);

-- Neither NULL test is mandatory.
SELECT b.id FROM loans l LEFT JOIN books b ON b.id = l.book
WHERE EXISTS (SELECT 1 FROM books x WHERE x.id = l.book AND (x.withdrawn IS NULL OR x.replaced_by IS NULL));

-- Only the withdrawal test holds.
SELECT b.id FROM loans l LEFT JOIN books b ON b.id = l.book
WHERE EXISTS (SELECT 1 FROM books x WHERE x.id = l.book AND x.withdrawn IS NULL)
   OR l.kind = 'map';

-- A single overlapping alternative defeats the proof.
SELECT b.id FROM loans l LEFT JOIN books b ON b.id = l.book
WHERE EXISTS (SELECT 1 FROM books x WHERE x.id = l.book AND x.withdrawn IS NULL AND x.replaced_by IS NULL)
   OR l.kind IN ('game', 'audio');

-- Shadowing makes the equality local.
SELECT b.id FROM loans l LEFT JOIN books b ON b.id = l.book
WHERE EXISTS (SELECT 1 FROM books l WHERE l.id = l.book AND l.withdrawn IS NULL AND l.replaced_by IS NULL);

-- Positional aliases can change which column is matched.
SELECT b.id FROM loans l LEFT JOIN books b ON b.id = l.book
WHERE EXISTS (SELECT 1 FROM books x(old_id, id, withdrawn, replaced_by) WHERE x.id = l.book AND x.withdrawn IS NULL AND x.replaced_by IS NULL);

-- An aggregate returns a row even without a match.
SELECT b.id FROM loans l LEFT JOIN books b ON b.id = l.book
WHERE EXISTS (SELECT count(*) FROM books x WHERE x.id = l.book AND x.withdrawn IS NULL AND x.replaced_by IS NULL);

-- Optional correlation cannot constrain this read.
SELECT b.id FROM loans l LEFT JOIN books b ON b.id = l.book
WHERE EXISTS (SELECT 1 FROM books x WHERE (x.id = l.book OR $1) AND x.withdrawn IS NULL AND x.replaced_by IS NULL);

-- An alternate join match bypasses the key.
SELECT b.id FROM loans l LEFT JOIN books b ON b.id = l.book OR b.id = l.other
WHERE EXISTS (SELECT 1 FROM books x WHERE x.id = l.book AND x.withdrawn IS NULL AND x.replaced_by IS NULL);

-- Same spelling in a local CTE does not establish table identity.
SELECT b.id FROM loans l LEFT JOIN books b ON b.id = l.book
WHERE EXISTS (WITH books AS (SELECT 1 AS id, NULL AS withdrawn, NULL AS replaced_by)
  SELECT 1 FROM books x WHERE x.id = l.book AND x.withdrawn IS NULL AND x.replaced_by IS NULL);

-- A parameter can select a kind that admits a book.
SELECT b.id FROM loans l LEFT JOIN books b ON b.id = l.book
WHERE EXISTS (SELECT 1 FROM books x WHERE x.id = l.book AND x.withdrawn IS NULL AND x.replaced_by IS NULL)
   OR l.kind = $1;

-- CHECK accepts UNKNOWN when the comparison includes a NULL.
SELECT b.id FROM reservations r LEFT JOIN books b ON b.id = r.book
WHERE EXISTS (SELECT 1 FROM books x WHERE x.id = r.book AND x.withdrawn IS NULL AND x.replaced_by IS NULL)
   OR r.kind = 'game';

-- Correlating on a non-unique column can find another row.
SELECT b.id FROM loans l LEFT JOIN books b ON b.book = l.book
WHERE EXISTS (SELECT 1 FROM books x WHERE x.book = l.book AND x.withdrawn IS NULL AND x.replaced_by IS NULL);

-- Neither lookup tests replaced_by.
SELECT b.id FROM loans l LEFT JOIN books b ON b.id = l.book
WHERE EXISTS (SELECT 1 FROM books x WHERE x.id = l.book AND x.book IS NULL)
  AND EXISTS (SELECT 1 FROM books x WHERE x.id = l.book AND x.withdrawn IS NULL);

-- An optional test cannot supply the second column.
SELECT b.id FROM loans l LEFT JOIN books b ON b.id = l.book
WHERE EXISTS (SELECT 1 FROM books x WHERE x.id = b.id AND x.withdrawn IS NULL)
  AND (EXISTS (SELECT 1 FROM books x WHERE x.id = b.id AND x.replaced_by IS NULL) OR l.kind = 'print');

-- Negating the lookup reverses its meaning.
SELECT b.id FROM loans l LEFT JOIN books b ON b.id = l.book
WHERE b.withdrawn IS NULL
  AND NOT EXISTS (SELECT 1 FROM books x WHERE x.id = b.id AND x.replaced_by IS NULL AND x.withdrawn IS NULL);

-- The second alias has its own key and lacks the replacement test.
SELECT b.id, c.id FROM loans l
LEFT JOIN books b ON b.id = l.book
LEFT JOIN books c ON c.id = l.other
WHERE EXISTS (SELECT 1 FROM books x WHERE x.id = b.id AND x.withdrawn IS NULL)
  AND EXISTS (SELECT 1 FROM books x WHERE x.id = b.id AND x.replaced_by IS NULL)
  AND c.withdrawn IS NULL;

-- A local alias shadows the joined alias.
SELECT b.id FROM loans l LEFT JOIN books b ON b.id = l.book
WHERE EXISTS (SELECT 1 FROM books b WHERE b.id = b.id AND b.withdrawn IS NULL AND b.replaced_by IS NULL);

-- ON can hide a replaced book that the source-key lookup still reads.
SELECT b.id FROM loans l LEFT JOIN books b ON b.id = l.book AND b.replaced_by IS NULL
WHERE EXISTS (SELECT 1 FROM books x WHERE x.id = l.book AND x.withdrawn IS NULL);
