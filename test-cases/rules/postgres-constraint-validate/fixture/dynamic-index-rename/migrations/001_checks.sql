CREATE TABLE votes (id uuid PRIMARY KEY, weight int);
ALTER TABLE votes ADD CONSTRAINT votes_weight_check CHECK (weight > 0) NOT VALID;
ALTER TABLE votes VALIDATE CONSTRAINT votes_weight_check;
CREATE TABLE bookings (id uuid PRIMARY KEY, room_id uuid, seats int,
  CONSTRAINT bookings_one_room EXCLUDE USING hash (room_id WITH =));
ALTER TABLE bookings ADD CONSTRAINT bookings_seats_check CHECK (seats > 0) NOT VALID;
ALTER TABLE bookings VALIDATE CONSTRAINT bookings_seats_check;
