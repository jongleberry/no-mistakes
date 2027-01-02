CREATE TABLE base (resumed_on timestamp, secret text, fee_cents bigint);
CREATE TABLE child (paused boolean) INHERITS (base);
CREATE TABLE restricted () INHERITS (base);
CREATE TABLE explicit_cost (extra_cents text) INHERITS (base);
