CREATE TABLE users (id integer PRIMARY KEY, note text);
CREATE INDEX "idx.note" ON users (note);
CREATE INDEX idx_note_and_id ON users (note, id);
