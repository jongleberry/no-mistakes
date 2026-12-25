CREATE TABLE members (id uuid PRIMARY KEY);
CREATE TABLE events (id uuid PRIMARY KEY);
CREATE TABLE badges ( -- fk-index-allow: events are never deleted
  id uuid PRIMARY KEY,
  owner_id uuid REFERENCES members (id) ON DELETE CASCADE,
  giver_id uuid REFERENCES members (id) ON DELETE CASCADE,
  event_id uuid,
  FOREIGN KEY (event_id) REFERENCES events (id) ON DELETE CASCADE
);
CREATE INDEX badges_owner_id_idx ON badges (owner_id);
CREATE INDEX badges_giver_id_idx ON badges (giver_id);
CREATE INDEX badges_event_id_idx ON badges (event_id);
