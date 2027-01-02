CREATE TYPE costs AS (paused boolean, fee_cents bigint, resumed_on timestamp);
CREATE TABLE typed OF costs (paused WITH OPTIONS NOT NULL, fee_cents WITH OPTIONS NOT NULL);
CREATE TABLE priced OF costs;
