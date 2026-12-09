CREATE TABLE users (id uuid PRIMARY KEY);
CREATE TABLE sessions (reviewer_user_id uuid);
CREATE TABLE dependent (external_id text REFERENCES shared.orders);

CREATE TABLE account_members (
  account_id uuid,
  user_id uuid,
  external_id text,
  PRIMARY KEY (account_id, user_id),
  FOREIGN KEY (user_id) REFERENCES users(id)
);
CREATE TABLE seat_grants (
  account_id uuid,
  reviewer_user_id uuid,
  FOREIGN KEY (account_id, reviewer_user_id) REFERENCES account_members(account_id, user_id)
);
ALTER TABLE account_members
  ADD CONSTRAINT account_members_external_fk FOREIGN KEY (external_id) REFERENCES shared.orders;

CREATE SCHEMA shared;
CREATE TABLE shared.account_members (
  account_id uuid,
  user_id uuid,
  PRIMARY KEY (account_id, user_id),
  FOREIGN KEY (user_id) REFERENCES public.users(id)
);
CREATE TABLE shared_grants (
  account_id uuid,
  reviewer_user_id uuid,
  FOREIGN KEY (account_id, reviewer_user_id) REFERENCES shared.account_members(account_id, user_id)
);
