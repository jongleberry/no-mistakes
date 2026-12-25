-- Neither one is validated after it was added again.
ALTER TABLE votes DROP CONSTRAINT votes_weight_check;
ALTER TABLE votes ADD CONSTRAINT votes_weight_check CHECK (weight > 1) NOT VALID;
ALTER TABLE bookings DROP CONSTRAINT bookings_seats_check;
ALTER TABLE bookings ADD CONSTRAINT bookings_seats_check CHECK (seats > 1) NOT VALID;
