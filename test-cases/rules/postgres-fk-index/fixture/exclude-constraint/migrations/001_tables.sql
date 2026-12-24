CREATE EXTENSION IF NOT EXISTS btree_gist;
CREATE TABLE rooms (site_id uuid, id uuid, floor_id uuid, PRIMARY KEY (site_id, id, floor_id));
-- The index of the key follows in the same file.
CREATE TABLE IF NOT EXISTS bookings (
  id uuid PRIMARY KEY,
  site_id uuid NOT NULL,
  room_id uuid NOT NULL,
  floor_id uuid NOT NULL,
  during tstzrange NOT NULL,
  CONSTRAINT bookings_room_fk FOREIGN KEY (site_id, room_id, floor_id) REFERENCES rooms (site_id, id, floor_id),
  CONSTRAINT bookings_no_overlap EXCLUDE USING gist (room_id WITH =, during WITH &&)
);
CREATE INDEX IF NOT EXISTS bookings_room_idx ON bookings (site_id, room_id, floor_id);

-- Here the constraint comes after the index.
CREATE TABLE repairs (id uuid PRIMARY KEY, site_id uuid, room_id uuid, floor_id uuid, during tstzrange,
  CONSTRAINT repairs_room_fk FOREIGN KEY (site_id, room_id, floor_id) REFERENCES rooms (site_id, id, floor_id));
CREATE INDEX repairs_room_idx ON repairs (site_id, room_id, floor_id);
ALTER TABLE repairs ADD CONSTRAINT repairs_no_overlap EXCLUDE USING gist (room_id WITH =, during WITH &&);
