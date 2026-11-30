MERGE INTO (SELECT id FROM accounts) AS target USING incoming_accounts AS source
ON target.id = source.id WHEN MATCHED THEN DELETE;
MERGE INTO generate_series(1, 3) AS target USING incoming_accounts AS source
ON target.id = source.id WHEN MATCHED THEN DELETE;
