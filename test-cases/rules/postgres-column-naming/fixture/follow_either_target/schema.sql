CREATE TABLE grants (
  account_id uuid,
  user_id uuid,
  team_id uuid
);

CREATE TABLE account_seats (
  seat_id uuid,
  account_id uuid
);

CREATE TABLE account_members (
  user_id uuid,
  account_id uuid
);

CREATE TABLE users (
  id uuid
);

ALTER TABLE users ADD UNIQUE (id);
ALTER TABLE account_seats ADD UNIQUE (account_id, seat_id);
ALTER TABLE account_members ADD UNIQUE (account_id, user_id);
ALTER TABLE grants ADD CONSTRAINT a FOREIGN KEY (account_id, user_id) REFERENCES account_seats (account_id, seat_id);
ALTER TABLE grants ADD CONSTRAINT b FOREIGN KEY (team_id, user_id) REFERENCES account_members (account_id, user_id);
ALTER TABLE account_members ADD CONSTRAINT user_fk FOREIGN KEY (user_id) REFERENCES users (id);
