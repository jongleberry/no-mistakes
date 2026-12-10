CREATE TABLE shelves (id integer PRIMARY KEY);
CREATE TABLE books (id integer PRIMARY KEY, shelf_id integer);
CREATE TABLE readers (id integer PRIMARY KEY);

DO $$ BEGIN
  IF NOT EXISTS (
    SELECT 1 FROM pg_constraint
    WHERE conname = 'books_shelf_fkey' AND conrelid = 'books'::regclass
  ) THEN
    ALTER TABLE books ADD CONSTRAINT books_shelf_fkey
      FOREIGN KEY (shelf_id) REFERENCES shelves(id) NOT VALID;
  END IF;
END $$;
ALTER TABLE books VALIDATE CONSTRAINT books_shelf_fkey;
