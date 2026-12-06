VACUUM (VERBOSE E'tr' 'ue') events;
VACUUM (VERBOSE E'tr' /* block */
'ue') events;
VACUUM (VERBOSE E'tr'
'\u12') events;
VACUUM (VERBOSE U&'!0074' '!0072' UESCAPE '!') events;
VACUUM (VERBOSE U&'\0074' /* block */
'\0072') events;
VACUUM (VERBOSE U&'!0074'
'!ZZZZ' UESCAPE '!') events;
VACUUM (VERBOSE U&'!0074'
'!0072' UESCAPE '0') events;
VACUUM (VERBOSE U&'tru'
'\00') events;
VACUUM (VERBOSE U&'true' UESCAPE '!'
'?') events;
VACUUM (VERBOSE U&'true'
'\0000') events;
VACUUM (BUFFER_USAGE_LIMIT U&'\0000') events;
VACUUM (VERBOSE U&'true' UESCAPE 'é') events;
PREPARE TRANSACTION U&'!0041' UESCAPE E'!!';
PREPARE TRANSACTION U&'!0041' UESCAPE $$é$$;
VACUUM (PARALLEL 0__0) events;
SET CONSTRAINTS postgres.public.events.unique DEFERRED;
PREPARE TRANSACTION E'caf\xc3'
'hello';
