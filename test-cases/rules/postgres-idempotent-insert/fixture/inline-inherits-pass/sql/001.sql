CREATE TABLE regional_entries (region text NOT NULL) INHERITS (base_entries);

INSERT INTO regional_entries (id, region)
VALUES (1, 'west')
ON CONFLICT (id) DO NOTHING;
