-- An exclusion constraint is not modeled, so that table's constraints are unknown.
CREATE TABLE bookings (
  room_id uuid,
  guest_id uuid,
  during tstzrange,
  PRIMARY KEY (room_id, guest_id),
  EXCLUDE USING gist (room_id WITH =, during WITH &&)
);

CREATE TABLE shifts (nurse_id uuid, ward_id uuid, during tstzrange, PRIMARY KEY (nurse_id, ward_id));
ALTER TABLE shifts ADD CONSTRAINT shifts_no_overlap EXCLUDE USING gist (nurse_id WITH =, during WITH &&);

-- A table beside them is still checked.
CREATE TABLE assignments (task_id uuid, worker_id uuid, PRIMARY KEY (task_id, worker_id));
