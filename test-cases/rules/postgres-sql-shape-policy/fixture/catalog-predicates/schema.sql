CREATE TABLE users (id uuid PRIMARY KEY);
CREATE TABLE items (id uuid PRIMARY KEY);
CREATE TABLE events (
    id uuid PRIMARY KEY,
    user_id uuid NOT NULL REFERENCES users (id),
    reviewer_id uuid REFERENCES users (id),
    item_id uuid REFERENCES items (id)
);
CREATE TABLE labels (
    label varchar NOT NULL,
    short_label varchar(12) NOT NULL,
    amount numeric(10,2) NOT NULL,
    recorded_at timestamp(3) with time zone NOT NULL
);
CREATE TABLE inherited_labels (label varchar);
ALTER TABLE inherited_labels ADD CONSTRAINT inherited_labels_label_not_null NOT NULL label NO INHERIT;
CREATE TABLE child_labels () INHERITS (inherited_labels);
INSERT INTO child_labels VALUES (NULL);
