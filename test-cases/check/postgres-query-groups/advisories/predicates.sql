SET search_path TO '$user', public;
SELECT id FROM orders WHERE created_at > now();
