CREATE TABLE items (
    id bigint PRIMARY KEY,
    status text NOT NULL,
    x integer,
    xisnull boolean,
    CONSTRAINT items_status_single_in CHECK (status IN ('draft')),
    CONSTRAINT items_x_check CHECK (x IS NULL)
);
