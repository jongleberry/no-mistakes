CREATE TABLE grant_uses (
  account_id uuid,
  user_id uuid
);

CREATE TABLE line_grants (
  account_id uuid,
  user_id uuid
);

CREATE TABLE account_members (
  account_id uuid,
  user_id uuid
);

CREATE TABLE users (
  id uuid
);

ALTER TABLE users ADD UNIQUE (id);
ALTER TABLE line_grants ADD UNIQUE (account_id, user_id);
ALTER TABLE account_members ADD UNIQUE (account_id, user_id);
ALTER TABLE grant_uses ADD CONSTRAINT fk FOREIGN KEY (account_id, user_id) REFERENCES line_grants (account_id, user_id);
ALTER TABLE line_grants ADD CONSTRAINT fk FOREIGN KEY (account_id, user_id) REFERENCES account_members (account_id, user_id);
ALTER TABLE account_members ADD CONSTRAINT user_fk FOREIGN KEY (user_id) REFERENCES users (id);
