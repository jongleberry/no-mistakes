CREATE TABLE shelves (id integer PRIMARY KEY);
CREATE TABLE books (id integer PRIMARY KEY, shelf_id integer);

DO $$ BEGIN
  IF NOT EXISTS (
    SELECT 1 FROM pg_constraint
    WHERE conname = 'books_shelf_fkey' AND conrelid = 'books'::regclass
  ) AND TRUE THEN
    ALTER TABLE books ADD CONSTRAINT books_shelf_fkey
      FOREIGN KEY (shelf_id) REFERENCES shelves(id) NOT VALID;
  END IF;
END $$;
ALTER TABLE books VALIDATE CONSTRAINT books_shelf_fkey;

CREATE MATERIALIZED VIEW book_totals AS
  SELECT "review::marker"(id) AS total FROM books;
CREATE UNIQUE INDEX book_totals_total ON book_totals (total);

CREATE VIEW "report::marker##[draft" AS SELECT id FROM other_books;
