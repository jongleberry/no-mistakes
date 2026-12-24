-- The constraint has an index of its own, and the rule does not read which keys that one
-- can serve. So the drop leaves the key undecided.
CREATE TABLE cleanings (id uuid PRIMARY KEY, site_id uuid, room_id uuid, floor_id uuid, during tstzrange,
  CONSTRAINT cleanings_room_fk FOREIGN KEY (site_id, room_id, floor_id) REFERENCES rooms (site_id, id, floor_id),
  CONSTRAINT cleanings_no_overlap EXCLUDE USING gist (room_id WITH =, during WITH &&));
CREATE INDEX cleanings_room_idx ON cleanings (site_id, room_id, floor_id);
