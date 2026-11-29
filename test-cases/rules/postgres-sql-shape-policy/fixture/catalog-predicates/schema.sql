CREATE TABLE users (id uuid PRIMARY KEY);
CREATE TABLE items (id uuid PRIMARY KEY);
CREATE TABLE events (
    id uuid PRIMARY KEY,
    user_id uuid NOT NULL REFERENCES users (id),
    reviewer_id uuid REFERENCES users (id),
    item_id uuid REFERENCES items (id)
);
