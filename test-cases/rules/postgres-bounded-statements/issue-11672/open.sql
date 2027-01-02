SELECT ARRAY(SELECT b.title FROM books b WHERE b.id = a.id OR b.title = $2)
FROM books a WHERE a.id = $1;

SELECT ARRAY(SELECT e.edition FROM editions e WHERE e.book_id = a.id)
FROM books a WHERE a.id = $1;

SELECT a.id FROM books a WHERE a.id = $1
AND a.title IN (SELECT b.title FROM books b WHERE b.author_id = a.id);

SELECT ARRAY(SELECT a.title FROM books a WHERE a.id = a.author_id)
FROM books a WHERE a.id = $1;

SELECT a.id FROM books a WHERE a.id = $1
AND a.title NOT IN (SELECT b.title FROM books b);

SELECT ARRAY(SELECT b.title FROM books b WHERE b.id = missing.id)
FROM books a WHERE a.id = $1;

SELECT ARRAY(SELECT b.title FROM books b WHERE b.id = a.id)
FROM unknown_rows a LIMIT 1;

SELECT ARRAY(SELECT b.title FROM books b WHERE b.id = a.id)
FROM unknown_source() a LIMIT 1;

SELECT a.id FROM books a WHERE a.id = $1
AND a.title = ANY (SELECT b.title FROM books b WHERE b.author_id = a.id);

SELECT a.id FROM books a WHERE a.id = $1
AND a.title <> ALL (SELECT b.title FROM books b WHERE b.author_id = a.id);

SELECT a.id FROM books a WHERE a.id = $1
AND a.title = ANY (ARRAY(SELECT b.title FROM books b WHERE b.author_id = a.id));

SELECT a.id FROM books a WHERE a.id = $1
AND 1 = ANY (SELECT e.edition FROM editions e WHERE e.book_id = a.id);

SELECT a.id FROM books a WHERE a.id = $1
AND a.title = ANY (SELECT b.title FROM books b WHERE b.isbn IS NOT DISTINCT FROM a.isbn);
