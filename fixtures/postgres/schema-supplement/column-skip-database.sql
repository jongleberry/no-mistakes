CREATE TABLE entries ("Legacy.Id" integer PRIMARY KEY, email text UNIQUE);
CREATE UNIQUE INDEX entries_email_cover_idx ON entries (email) INCLUDE ("Legacy.Id");
CREATE TABLE entry_links (
    id integer PRIMARY KEY,
    entry_id bigint REFERENCES entries ("Legacy.Id"),
    entry_email text REFERENCES entries (email)
);
