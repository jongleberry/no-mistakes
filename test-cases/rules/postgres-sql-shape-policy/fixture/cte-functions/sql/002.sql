WITH written AS (
    INSERT INTO events (id) VALUES (1)
    ON CONFLICT (id) WHERE clock_timestamp() IS NOT NULL DO NOTHING
    RETURNING id
)
SELECT * FROM written;
