DO $body$
BEGIN
  RAISE NOTICE 'private example',;
END
$body$;

DO $body$
BEGIN
  WHILE TRUE LOOP RAISE NOTICE 'loop message',;
  END LOOP;
END
$body$;

DO $body$
BEGIN
  NULL;
EXCEPTION WHEN OTHERS THEN RAISE NOTICE 'handler message',;
END
$body$;

DO $body$
BEGIN
  ASSERT 1 +, 'assertion message';
END
$body$;
