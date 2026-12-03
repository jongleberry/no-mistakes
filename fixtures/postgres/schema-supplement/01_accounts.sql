CREATE TABLE accounts (
    id bigint NOT NULL,
    email text
);
CREATE TABLE account_archive (LIKE accounts INCLUDING ALL);
