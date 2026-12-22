ALTER TABLE legacy_accounts ADD COLUMN nickname text;

INSERT INTO external_profiles (id, display_name)
VALUES (1, 'ada')
ON CONFLICT (id) DO UPDATE SET display_name = EXCLUDED.display_name;
