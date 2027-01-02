CREATE TABLE base (cancelled_on timestamp);
CREATE TABLE child (paused boolean, resumed_on text) INHERITS (base);
CREATE TABLE amounts (delta integer, fee_total integer GENERATED ALWAYS AS (abs(delta)) STORED);
CREATE TABLE copied (LIKE amounts INCLUDING GENERATED, fee_raw integer, fee_size integer);
CREATE TABLE explicit (LIKE amounts, paused boolean, resumed_on text, cancelled_on date);
CREATE TABLE measured (fee_raw integer, fee_size integer, fee_total integer) INHERITS (amounts);
CREATE TABLE child_default (fee_total integer DEFAULT 0) INHERITS (base);
CREATE TABLE child_identity (fee_total integer GENERATED ALWAYS AS IDENTITY) INHERITS (base);
CREATE TABLE child_serial (fee_total serial) INHERITS (base);
