SELECT ARRAY(SELECT b.title FROM books b WHERE b.id = a.author_id)
FROM books a WHERE a.id = $1;

SELECT a.id FROM books a WHERE a.id = $1
AND a.title IN (SELECT b.title FROM books b WHERE b.id = a.author_id);

SELECT a.id FROM books a WHERE a.id = $1
AND a.title = ANY(ARRAY(SELECT b.title FROM books b WHERE b.id = a.author_id));

SELECT ARRAY(
  SELECT b.title FROM books b WHERE b.id = batch.book_id
  AND (SELECT b.title) = (SELECT batch.title)
)
FROM unnest($1::uuid[], $2::text[]) WITH ORDINALITY AS batch(book_id, title, pos);

SELECT ARRAY(SELECT e.edition FROM editions e WHERE e.book_id = a.id AND e.edition = a.pos)
FROM unnest($1::uuid[]) WITH ORDINALITY AS a(id, pos);

SELECT a.id FROM books a WHERE a.id = $1
AND a.title NOT IN (SELECT b.title FROM books b WHERE b.id = a.author_id);

SELECT a.id FROM books a WHERE a.id = $1
AND a.title = ANY (SELECT b.title FROM books b WHERE b.id = a.author_id);
