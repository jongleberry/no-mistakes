CREATE TYPE invitation_kind AS ENUM ('friend', 'guest');
CREATE DOMAIN note AS jsonb;

CREATE TABLE articles (
  id bigint PRIMARY KEY,
  title text NOT NULL,
  has_links boolean NOT NULL DEFAULT false
);

CREATE TABLE invitations (
  id bigint PRIMARY KEY,
  account_id bigint NOT NULL,
  invited_id bigint NOT NULL,
  kind invitation_kind NOT NULL
);

CREATE TABLE events (
  id bigint PRIMARY KEY,
  account_id bigint NOT NULL,
  payload jsonb NOT NULL DEFAULT '{}',
  remark note
);
