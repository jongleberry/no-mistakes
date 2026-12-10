CREATE TABLE accounts (
    id bigint NOT NULL,
    display_name text
);
CREATE TABLE account_archive (LIKE legacy_archive_template INCLUDING ALL);
