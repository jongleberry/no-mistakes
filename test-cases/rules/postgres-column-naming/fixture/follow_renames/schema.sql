CREATE TABLE grants (
  account_id uuid,
  member_user_id uuid
);

CREATE TABLE account_members (
  account_id uuid,
  user_id uuid
);

CREATE TABLE users (
  id uuid
);

ALTER TABLE users ADD UNIQUE (id);
ALTER TABLE account_members ADD UNIQUE (account_id, user_id);
ALTER TABLE grants ADD CONSTRAINT fk FOREIGN KEY (account_id, member_user_id) REFERENCES account_members (account_id, user_id);
ALTER TABLE account_members ADD CONSTRAINT user_fk FOREIGN KEY (user_id) REFERENCES users (id);
