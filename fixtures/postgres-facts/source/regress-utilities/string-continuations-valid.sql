VACUUM (VERBOSE E'tr'
'ue') events;
VACUUM (VERBOSE E'\x74'
'rue') events;
VACUUM (VERBOSE E'tr' -- line comment
'ue') events;
VACUUM (VERBOSE U&'\0074'
'\0072\0075\0065') events;
VACUUM (VERBOSE U&'!0074'
'!0072!0075!0065' UESCAPE '!') events;
COMMENT ON CONSTRAINT c ON events IS U&'!0041'
'!0042' /* trailing comment */ UESCAPE '!';
VACUUM (VERBOSE U&'true' UESCAPE '!'
'') events;
VACUUM (VERBOSE U&'tr'
'\00'
'75e') events;
VACUUM (VERBOSE U&'tr\00'
'75e') events;
VACUUM app.public.events;
PREPARE TRANSACTION U&'!0041' UESCAPE E'!';
PREPARE TRANSACTION U&'!0041' UESCAPE $$!$$;
VACUUM (PARALLEL 0_0, BUFFER_USAGE_LIMIT 1_024) postgres.public.events;
SET CONSTRAINTS postgres.public.events_unique DEFERRED;
PREPARE TRANSACTION E'caf\xc3'
'\xa9';
