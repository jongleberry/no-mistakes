CREATE TABLE archive_settings (
  archive regclass DEFAULT 'public.events_archive'::regclass
);
CREATE FUNCTION watch_archive() RETURNS trigger LANGUAGE plpgsql AS $function$
BEGIN
  RETURN NEW;
END
$function$;
CREATE CONSTRAINT TRIGGER archive_reference AFTER INSERT ON archive_settings
  FROM events_archive DEFERRABLE INITIALLY DEFERRED
  FOR EACH ROW EXECUTE FUNCTION watch_archive();
