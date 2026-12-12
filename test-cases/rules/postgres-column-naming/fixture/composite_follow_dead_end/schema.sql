CREATE TABLE seat_grants (
  account_id uuid,
  user_id uuid
);

CREATE TABLE account_seats (
  account_id uuid,
  seat_id uuid
);

ALTER TABLE account_seats ADD UNIQUE (account_id, seat_id);
ALTER TABLE seat_grants ADD CONSTRAINT fk FOREIGN KEY (account_id, user_id) REFERENCES account_seats (account_id, seat_id);
