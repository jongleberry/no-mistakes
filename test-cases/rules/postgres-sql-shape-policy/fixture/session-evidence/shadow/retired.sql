SET search_path TO retired, public;
CREATE TABLE IF NOT EXISTS items (active integer);
RESET search_path;
SELECT COUNT(active) FROM items;
