CREATE TABLE users (id integer PRIMARY KEY, note text);
CREATE TABLE "Users" (id integer PRIMARY KEY, note text);
CREATE INDEX users_note ON "Users" (note);
CREATE INDEX users_note_and_id ON "Users" (note, id);
