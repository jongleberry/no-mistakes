CREATE TYPE booking_kind AS ENUM ('single', 'double');
CREATE DOMAIN note AS jsonb;

CREATE TABLE articles (
  id bigint PRIMARY KEY,
  title text NOT NULL,
  has_cover boolean NOT NULL DEFAULT false
);

CREATE TABLE bookings (
  id bigint PRIMARY KEY,
  account_id bigint NOT NULL,
  guest_id bigint NOT NULL,
  kind booking_kind NOT NULL
);

CREATE TABLE events (
  id bigint PRIMARY KEY,
  account_id bigint NOT NULL,
  payload jsonb NOT NULL DEFAULT '{}',
  remark note
);
