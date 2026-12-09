CREATE TABLE accounts (
    id uuid PRIMARY KEY,
    email text NOT NULL UNIQUE,
    label text,
    fingerprint text UNIQUE,
    token uuid,
    handle text UNIQUE NULLS NOT DISTINCT
);

CREATE TABLE events (
    account_id uuid REFERENCES accounts (id),
    period integer NOT NULL,
    payload jsonb
) PARTITION BY RANGE (period);
CREATE TABLE events_2026 PARTITION OF events FOR VALUES FROM (2026) TO (2027);

CREATE INDEX accounts_label_idx ON accounts (label);
CREATE INDEX accounts_label_id_idx ON accounts (label, id);

CREATE INDEX accounts_present_email_idx ON accounts (email) WHERE email IS NOT NULL;
CREATE INDEX accounts_id_text_idx ON accounts ((id::text));
CREATE INDEX accounts_labelled_id_idx ON accounts ((replace(id::text, $tag$A  B$tag$, '')));
