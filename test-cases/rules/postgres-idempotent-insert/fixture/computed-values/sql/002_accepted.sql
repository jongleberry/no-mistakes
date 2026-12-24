-- the proposed value
INSERT INTO users (id, name, email, state, cents) VALUES ($1, $2, $3, $4, $5)
ON CONFLICT (id) DO UPDATE SET name = EXCLUDED.name;
-- trimmed
INSERT INTO users (id, name, email, state, cents) VALUES ($1, $2, $3, $4, $5)
ON CONFLICT (id) DO UPDATE SET name = trim(EXCLUDED.name);
-- trimmed characters
INSERT INTO users (id, name, email, state, cents) VALUES ($1, $2, $3, $4, $5)
ON CONFLICT (id) DO UPDATE SET name = trim(BOTH '-' FROM EXCLUDED.name);
-- an empty string becomes null
INSERT INTO users (id, name, email, state, cents) VALUES ($1, $2, $3, $4, $5)
ON CONFLICT (id) DO UPDATE SET name = NULLIF(EXCLUDED.name, '');
-- a double-colon cast
INSERT INTO users (id, name, email, state, cents) VALUES ($1, $2, $3, $4, $5)
ON CONFLICT (id) DO UPDATE SET cents = EXCLUDED.cents::bigint;
-- a CAST
INSERT INTO users (id, name, email, state, cents) VALUES ($1, $2, $3, $4, $5)
ON CONFLICT (id) DO UPDATE SET cents = CAST(EXCLUDED.cents AS numeric(12, 2));
-- arithmetic
INSERT INTO users (id, name, email, state, cents) VALUES ($1, $2, $3, $4, $5)
ON CONFLICT (id) DO UPDATE SET cents = EXCLUDED.cents * 100;
-- a negated group
INSERT INTO users (id, name, email, state, cents) VALUES ($1, $2, $3, $4, $5)
ON CONFLICT (id) DO UPDATE SET cents = -(EXCLUDED.cents + 1);
-- a cast literal
INSERT INTO users (id, name, email, state, cents) VALUES ($1, $2, $3, $4, $5)
ON CONFLICT (id) DO UPDATE SET state = 'active'::text;
-- a cast JSON literal
INSERT INTO users (id, name, email, state, cents) VALUES ($1, $2, $3, $4, $5)
ON CONFLICT (id) DO UPDATE SET settings = '{}'::jsonb;
-- lower case
INSERT INTO users (id, name, email, state, cents) VALUES ($1, $2, $3, $4, $5)
ON CONFLICT (id) DO UPDATE SET email = lower(EXCLUDED.email);
-- nested calls
INSERT INTO users (id, name, email, state, cents) VALUES ($1, $2, $3, $4, $5)
ON CONFLICT (id) DO UPDATE SET email = NULLIF(lower(btrim(EXCLUDED.email)), '');
-- joined text
INSERT INTO users (id, name, email, state, cents) VALUES ($1, $2, $3, $4, $5)
ON CONFLICT (id) DO UPDATE SET name = EXCLUDED.name || ' ' || EXCLUDED.email;
-- replaced text
INSERT INTO users (id, name, email, state, cents) VALUES ($1, $2, $3, $4, $5)
ON CONFLICT (id) DO UPDATE SET name = regexp_replace(EXCLUDED.name, '\s+', ' ', 'g');
-- a substring
INSERT INTO users (id, name, email, state, cents) VALUES ($1, $2, $3, $4, $5)
ON CONFLICT (id) DO UPDATE SET name = substring(EXCLUDED.name FROM 1 FOR 80);
-- a leading part
INSERT INTO users (id, name, email, state, cents) VALUES ($1, $2, $3, $4, $5)
ON CONFLICT (id) DO UPDATE SET name = left(EXCLUDED.name, 80);
-- a rounded value
INSERT INTO users (id, name, email, state, cents) VALUES ($1, $2, $3, $4, $5)
ON CONFLICT (id) DO UPDATE SET cents = round(EXCLUDED.cents / 100);
-- a rounded-up value
INSERT INTO users (id, name, email, state, cents) VALUES ($1, $2, $3, $4, $5)
ON CONFLICT (id) DO UPDATE SET cents = ceil(EXCLUDED.cents);
-- a rounded-down value
INSERT INTO users (id, name, email, state, cents) VALUES ($1, $2, $3, $4, $5)
ON CONFLICT (id) DO UPDATE SET cents = floor(EXCLUDED.cents);
-- a default for a computed value
INSERT INTO users (id, name, email, state, cents) VALUES ($1, $2, $3, $4, $5)
ON CONFLICT (id) DO UPDATE SET name = COALESCE(NULLIF(EXCLUDED.name, ''), 'unknown');
-- the stored value wins over a computed one
INSERT INTO users (id, name, email, state, cents) VALUES ($1, $2, $3, $4, $5)
ON CONFLICT (id) DO UPDATE SET name = COALESCE(users.name, trim(EXCLUDED.name));
-- the larger of the stored and a computed value
INSERT INTO users (id, name, email, state, cents) VALUES ($1, $2, $3, $4, $5)
ON CONFLICT (id) DO UPDATE SET visits = GREATEST(users.visits, EXCLUDED.visits * 2);
-- a default inside a computation
INSERT INTO users (id, name, email, state, cents) VALUES ($1, $2, $3, $4, $5)
ON CONFLICT (id) DO UPDATE SET name = trim(COALESCE(EXCLUDED.name, ''));
-- computed values in a column list
INSERT INTO users (id, name, email, state, cents) VALUES ($1, $2, $3, $4, $5)
ON CONFLICT (id) DO UPDATE SET (name, email) = (trim(EXCLUDED.name), lower(EXCLUDED.email));
-- a negated value
INSERT INTO users (id, name, email, state, cents) VALUES ($1, $2, $3, $4, $5)
ON CONFLICT (id) DO UPDATE SET cents = -EXCLUDED.cents;
-- a formatted value
INSERT INTO users (id, name, email, state, cents) VALUES ($1, $2, $3, $4, $5)
ON CONFLICT (id) DO UPDATE SET name = to_char(EXCLUDED.cents, 'FM999');
-- the start of a day
INSERT INTO users (id, name, email, state, cents) VALUES ($1, $2, $3, $4, $5)
ON CONFLICT (id) DO UPDATE SET seen_at = date_trunc('day', EXCLUDED.seen_at);
-- joined by a function
INSERT INTO users (id, name, email, state, cents) VALUES ($1, $2, $3, $4, $5)
ON CONFLICT (id) DO UPDATE SET name = concat(EXCLUDED.name, ' ', EXCLUDED.email);
-- joined with a separator
INSERT INTO users (id, name, email, state, cents) VALUES ($1, $2, $3, $4, $5)
ON CONFLICT (id) DO UPDATE SET name = concat_ws(' ', EXCLUDED.name, EXCLUDED.email);
-- a cast to a date
INSERT INTO users (id, name, email, state, cents) VALUES ($1, $2, $3, $4, $5)
ON CONFLICT (id) DO UPDATE SET seen_at = EXCLUDED.seen_at::date;
-- a fixed date literal
INSERT INTO users (id, name, email, state, cents) VALUES ($1, $2, $3, $4, $5)
ON CONFLICT (id) DO UPDATE SET seen_at = '2024-01-31 08:00'::timestamptz;
-- one element of the proposed array
INSERT INTO users (id, name, email, state, cents) VALUES ($1, $2, $3, $4, $5)
ON CONFLICT (id) DO UPDATE SET name = EXCLUDED.labels[1];
-- the same element
INSERT INTO users (id, name, email, state, cents) VALUES ($1, $2, $3, $4, $5)
ON CONFLICT (id) DO UPDATE SET labels[1] = EXCLUDED.labels[1];
-- the same slice
INSERT INTO users (id, name, email, state, cents) VALUES ($1, $2, $3, $4, $5)
ON CONFLICT (id) DO UPDATE SET labels[1:1] = EXCLUDED.labels[1:1];
-- a field of a proposed composite
INSERT INTO users (id, name, email, state, cents) VALUES ($1, $2, $3, $4, $5)
ON CONFLICT (id) DO UPDATE SET name = (EXCLUDED.home).city;
-- trimmed characters as a second argument
INSERT INTO users (id, name, email, state, cents) VALUES ($1, $2, $3, $4, $5)
ON CONFLICT (id) DO UPDATE SET name = trim(EXCLUDED.name, '-');
-- days added to a date
INSERT INTO users (id, name, email, state, cents) VALUES ($1, $2, $3, $4, $5)
ON CONFLICT (id) DO UPDATE SET due = EXCLUDED.due + 7;
-- a day added to a time, without the word interval
INSERT INTO users (id, name, email, state, cents) VALUES ($1, $2, $3, $4, $5)
ON CONFLICT (id) DO UPDATE SET seen_at = EXCLUDED.seen_at + '1 day';
-- lengths under their other names
INSERT INTO users (id, name, email, state, cents) VALUES ($1, $2, $3, $4, $5)
ON CONFLICT (id) DO UPDATE SET cents = character_length(EXCLUDED.name) + octet_length(EXCLUDED.email);
