CREATE TABLE parcels (
  link_kind text,
  link_key bigint,
  paused boolean,
  paused_by text, -- no-mistakes-disable-line postgres-table-shape
  freight_cents int8,
  tax_cents numeric(8,2),
  token uuid PRIMARY KEY DEFAULT app.next_token(),
  "TOKEN" uuid,
  issued_on timestamp GENERATED ALWAYS AS (token_time("TOKEN")) STORED
);
CREATE TABLE retries (paused boolean, paused_by text);
CREATE TABLE discarded (paused boolean);
CREATE TABLE shadow ("TOKEN" uuid PRIMARY KEY DEFAULT next_token(), token uuid, issued_on timestamp);
CREATE TABLE fallback (token uuid PRIMARY KEY DEFAULT coalesce(next_token(), NULL), issued_on timestamp);
CREATE TABLE optional (token uuid PRIMARY KEY DEFAULT next_token());
CREATE TABLE verified (token uuid PRIMARY KEY DEFAULT "next_token"(), issued_on timestamp GENERATED ALWAYS AS (app.token_time("token")) STORED);
CREATE TABLE revised (token uuid PRIMARY KEY DEFAULT next_token(), issued_on timestamp);
CREATE TABLE good (paused boolean, resumed_on timestamp);
CREATE TABLE derived AS SELECT true AS paused;
SELECT true AS paused;
CREATE TABLE parcels_copy (link_kind text, link_key bigint);
CREATE TABLE parcels_alias (link_kind text, link_key bigint GENERATED ALWAYS AS (1) STORED);
CREATE TABLE reverse_alias (link_kind text GENERATED ALWAYS AS ('x') STORED, link_key bigint);
CREATE TABLE composite_key (token uuid, other uuid DEFAULT next_token(), issued_on timestamp, PRIMARY KEY (token, other));
CREATE TABLE alternate (token uuid DEFAULT "NEXT_TOKEN"(), issued_on timestamp, PRIMARY KEY (token));
CREATE TABLE wrapped (token uuid DEFAULT (next_token())::uuid, issued_on timestamp GENERATED ALWAYS AS (coalesce(token_time(token), now())) STORED, PRIMARY KEY (token));
CREATE TABLE hidden (
  -- no-mistakes-disable-next-line postgres-table-shape
  paused boolean
);
CREATE TABLE stored_cost (charge decimal(8, 2), net_cents bigint[], net_unit text);
CREATE TABLE dated (stamp_on date);
CREATE TABLE timed (stamp_on text);
CREATE TABLE exact (stamp_on timestamp, net_cents int4, net_unit text);
CREATE TABLE inherited_copy (LIKE good, paused_again boolean);
