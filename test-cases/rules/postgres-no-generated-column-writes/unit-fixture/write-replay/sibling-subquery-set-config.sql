SET search_path TO public;
SELECT set_config('search_path', 'public', TRUE::boolean), (SELECT set_config('search_path', 'audit', false));
UPDATE items SET g = 1;
