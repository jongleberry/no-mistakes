-- deadlock-safe: queue moves serialize competing reorders

SELECT id FROM playlists WHERE id = 1 FOR UPDATE;
SELECT id FROM playlists WHERE id = 2 FOR UPDATE NOWAIT;

SELECT '-- deadlock-safe: a SQL string is not a comment';
SELECT id FROM playlists WHERE id = 3 FOR SHARE;
