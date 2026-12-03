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
