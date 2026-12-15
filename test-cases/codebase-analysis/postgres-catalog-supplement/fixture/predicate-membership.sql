CREATE TABLE orders (
    phase varchar,
    CONSTRAINT unchanged CHECK (phase IN ('paid')),
    CONSTRAINT excluded CHECK (phase NOT IN ('held')),
    CONSTRAINT text_drift CHECK (phase IN ('paid')),
    CONSTRAINT bounded_drift CHECK (phase IN ('paid'))
);
