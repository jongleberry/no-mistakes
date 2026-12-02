CREATE TABLE users (id integer PRIMARY KEY, region text, note text);
CREATE TABLE "Users" (id integer PRIMARY KEY, region text, note text);
CREATE INDEX users_region ON users (region);
CREATE INDEX users_region_and_id ON users (region, id);
CREATE INDEX users_note ON "Users" (note);
CREATE INDEX users_note_and_id ON "Users" (note, id);
CREATE INDEX quoted_region ON "Users" (region);
CREATE INDEX quoted_region_and_id ON "Users" (region, id);
