CREATE PROCEDURE refresh_widgets() LANGUAGE SQL
BEGIN ATOMIC
  ALTER TABLE widgets ADD COLUMN refreshed boolean;
END;
