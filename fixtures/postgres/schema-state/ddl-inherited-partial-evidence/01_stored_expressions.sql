CREATE TABLE left_expr (
    id int,
    amount int DEFAULT 5,
    calc int GENERATED ALWAYS AS (id + 1) STORED
);
CREATE TABLE right_expr (
    id int,
    amount int DEFAULT 5,
    calc int GENERATED ALWAYS AS (id + 1) STORED
);
CREATE TABLE identical_expr () INHERITS (left_expr, right_expr);

CREATE TABLE other_expr (
    id int,
    calc int GENERATED ALWAYS AS (id + 2) STORED
);
CREATE TABLE overridden_expr (calc int GENERATED ALWAYS AS (id + 3) STORED)
    INHERITS (left_expr, other_expr);

CREATE TABLE canonical_type (id integer);
CREATE TABLE compatible_spelling (id pg_catalog.int4) INHERITS (canonical_type);
CREATE TABLE custom_spelling (id public.custom_int) INHERITS (canonical_type);
