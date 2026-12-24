-- a counter
INSERT INTO users (id, name, email, state, cents) VALUES ($1, $2, $3, $4, $5)
ON CONFLICT (id) DO UPDATE SET visits = users.visits + 1;
-- a counter with a bare name
INSERT INTO users (id, name, email, state, cents) VALUES ($1, $2, $3, $4, $5)
ON CONFLICT (id) DO UPDATE SET visits = visits + 1;
-- a counter behind a cast
INSERT INTO users (id, name, email, state, cents) VALUES ($1, $2, $3, $4, $5)
ON CONFLICT (id) DO UPDATE SET visits = (users.visits + EXCLUDED.visits)::integer;
-- appended text
INSERT INTO users (id, name, email, state, cents) VALUES ($1, $2, $3, $4, $5)
ON CONFLICT (id) DO UPDATE SET name = users.name || EXCLUDED.name;
-- the stored value of another column
INSERT INTO users (id, name, email, state, cents) VALUES ($1, $2, $3, $4, $5)
ON CONFLICT (id) DO UPDATE SET name = lower(users.email);
-- the same column, computed again
INSERT INTO users (id, name, email, state, cents) VALUES ($1, $2, $3, $4, $5)
ON CONFLICT (id) DO UPDATE SET name = trim(users.name);
-- a counter inside COALESCE
INSERT INTO users (id, name, email, state, cents) VALUES ($1, $2, $3, $4, $5)
ON CONFLICT (id) DO UPDATE SET visits = COALESCE(users.visits + 1, 1);
-- a project function
INSERT INTO users (id, name, email, state, cents) VALUES ($1, $2, $3, $4, $5)
ON CONFLICT (id) DO UPDATE SET name = normalize_name(EXCLUDED.name);
-- a function of a schema
INSERT INTO users (id, name, email, state, cents) VALUES ($1, $2, $3, $4, $5)
ON CONFLICT (id) DO UPDATE SET name = app.lower(EXCLUDED.name);
-- a quoted function
INSERT INTO users (id, name, email, state, cents) VALUES ($1, $2, $3, $4, $5)
ON CONFLICT (id) DO UPDATE SET name = "lower"(EXCLUDED.name);
-- a volatile function inside a listed one
INSERT INTO users (id, name, email, state, cents) VALUES ($1, $2, $3, $4, $5)
ON CONFLICT (id) DO UPDATE SET name = md5(random()::text);
-- a time of the replay
INSERT INTO users (id, name, email, state, cents) VALUES ($1, $2, $3, $4, $5)
ON CONFLICT (id) DO UPDATE SET seen_at = now() - interval '1 day';
-- a relative time literal
INSERT INTO users (id, name, email, state, cents) VALUES ($1, $2, $3, $4, $5)
ON CONFLICT (id) DO UPDATE SET seen_at = 'tomorrow 08:00'::timestamptz;
-- a relative literal through text
INSERT INTO users (id, name, email, state, cents) VALUES ($1, $2, $3, $4, $5)
ON CONFLICT (id) DO UPDATE SET name = 'now'::text;
-- a bind parameter
INSERT INTO users (id, name, email, state, cents) VALUES ($1, $2, $3, $4, $5)
ON CONFLICT (id) DO UPDATE SET name = trim($6);
-- a subquery
INSERT INTO users (id, name, email, state, cents) VALUES ($1, $2, $3, $4, $5)
ON CONFLICT (id) DO UPDATE SET name = trim((SELECT label FROM tags LIMIT 1));
-- a type of the project
INSERT INTO users (id, name, email, state, cents) VALUES ($1, $2, $3, $4, $5)
ON CONFLICT (id) DO UPDATE SET state = EXCLUDED.state::user_state;
-- a CASE
INSERT INTO users (id, name, email, state, cents) VALUES ($1, $2, $3, $4, $5)
ON CONFLICT (id) DO UPDATE SET name = CASE WHEN EXCLUDED.name = '' THEN NULL ELSE EXCLUDED.name END;
-- an unlisted operator
INSERT INTO users (id, name, email, state, cents) VALUES ($1, $2, $3, $4, $5)
ON CONFLICT (id) DO UPDATE SET settings = EXCLUDED.settings - 'draft' #- '{a}';
-- the arbiter column
INSERT INTO tags (id, name) VALUES ($1, $2)
ON CONFLICT (name) DO UPDATE SET name = trim(EXCLUDED.name);
-- a dependency of an expression arbiter
INSERT INTO users (id, email, state, cents) VALUES ($1, $2, $3, $4)
ON CONFLICT (lower(email)) DO UPDATE SET email = lower(EXCLUDED.email);
-- a counter beside a computed value in a column list
INSERT INTO users (id, name, email, state, cents) VALUES ($1, $2, $3, $4, $5)
ON CONFLICT (id) DO UPDATE SET (name, visits) = (trim(EXCLUDED.name), users.visits + 1);
-- a stored value, negated on each run
INSERT INTO users (id, name, email, state, cents) VALUES ($1, $2, $3, $4, $5)
ON CONFLICT (id) DO UPDATE SET visits = -users.visits;
-- a negated arbiter column
INSERT INTO users (id, name, email, state, cents) VALUES ($1, $2, $3, $4, $5)
ON CONFLICT (cents) DO UPDATE SET cents = -EXCLUDED.cents;
-- stored text, joined again
INSERT INTO users (id, name, email, state, cents) VALUES ($1, $2, $3, $4, $5)
ON CONFLICT (id) DO UPDATE SET name = concat(users.name, EXCLUDED.name);
-- the day of the replay
INSERT INTO users (id, name, email, state, cents) VALUES ($1, $2, $3, $4, $5)
ON CONFLICT (id) DO UPDATE SET seen_at = date_trunc('day', now());
-- a cast of a relative date
INSERT INTO users (id, name, email, state, cents) VALUES ($1, $2, $3, $4, $5)
ON CONFLICT (id) DO UPDATE SET seen_at = 'today'::date;
-- a relative date inside a call
INSERT INTO users (id, name, email, state, cents) VALUES ($1, $2, $3, $4, $5)
ON CONFLICT (id) DO UPDATE SET seen_at = trim(' yesterday ')::date;
-- an element of the stored array
INSERT INTO users (id, name, email, state, cents) VALUES ($1, $2, $3, $4, $5)
ON CONFLICT (id) DO UPDATE SET name = users.labels[1];
-- a slice of the stored array
INSERT INTO users (id, name, email, state, cents) VALUES ($1, $2, $3, $4, $5)
ON CONFLICT (id) DO UPDATE SET labels[1:1] = users.labels[1:1];
-- a proposed element at a stored position
INSERT INTO users (id, name, email, state, cents) VALUES ($1, $2, $3, $4, $5)
ON CONFLICT (id) DO UPDATE SET name = EXCLUDED.labels[users.visits];
-- a field of the stored composite
INSERT INTO users (id, name, email, state, cents) VALUES ($1, $2, $3, $4, $5)
ON CONFLICT (id) DO UPDATE SET name = (users.home).city;
-- trimmed characters from the stored row
INSERT INTO users (id, name, email, state, cents) VALUES ($1, $2, $3, $4, $5)
ON CONFLICT (id) DO UPDATE SET name = trim(EXCLUDED.name, users.state);
-- an interval literal
INSERT INTO users (id, name, email, state, cents) VALUES ($1, $2, $3, $4, $5)
ON CONFLICT (id) DO UPDATE SET seen_at = EXCLUDED.seen_at + interval '1 day';
