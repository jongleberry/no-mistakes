CREATE TABLE users (id uuid PRIMARY KEY);
CREATE TABLE items (id uuid PRIMARY KEY);
CREATE TABLE events (
    id uuid PRIMARY KEY,
    user_id uuid NOT NULL REFERENCES users (id),
    reviewer_id uuid REFERENCES users (id),
    item_id uuid REFERENCES items (id)
);
CREATE DOMAIN label_domain AS text;
CREATE TABLE labels (
    label varchar NOT NULL,
    short_label varchar(12) NOT NULL,
    amount numeric(10,2) NOT NULL,
    recorded_at timestamp(3) with time zone NOT NULL,
    address inet NOT NULL,
    network cidr NOT NULL,
    domain_code label_domain NOT NULL
);
CREATE TABLE inherited_labels (label varchar);
ALTER TABLE inherited_labels ADD CONSTRAINT inherited_labels_label_not_null NOT NULL label NO INHERIT;
CREATE TABLE child_labels () INHERITS (inherited_labels);
INSERT INTO child_labels VALUES (NULL);
CREATE TABLE inherited_events (
    id uuid PRIMARY KEY,
    user_id uuid NOT NULL REFERENCES users (id),
    reviewer_id uuid REFERENCES users (id),
    item_id uuid REFERENCES items (id)
);
CREATE TABLE inherited_events_child () INHERITS (inherited_events);
CREATE TABLE "QuotedRows" ("Code" uuid NOT NULL);
CREATE TABLE text_users (id text PRIMARY KEY);
CREATE TABLE text_items (id text PRIMARY KEY);
CREATE TABLE text_events (
    id uuid PRIMARY KEY,
    user_id text NOT NULL REFERENCES text_users (id),
    item_id text REFERENCES text_items (id)
);
CREATE SCHEMA audit;
CREATE TABLE audit.events (id uuid PRIMARY KEY, auditor_id uuid NOT NULL);

CREATE TYPE event_meta AS (user_id uuid);
ALTER TABLE public.events ADD COLUMN meta event_meta;
ALTER TABLE events ADD CONSTRAINT "Events_Case_Key" UNIQUE (id);
