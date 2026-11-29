INSERT INTO event_types (name) VALUES ('login')
  ON CONFLICT (name) DO UPDATE SET name = EXCLUDED.name RETURNING id;

INSERT INTO event_types (name, label) VALUES ('login', 'Login')
  ON CONFLICT (name) DO UPDATE SET label = EXCLUDED.label;

INSERT INTO event_types (name, label) VALUES ('login', 'Login')
  ON CONFLICT (name) DO UPDATE SET name = EXCLUDED.label;

INSERT INTO event_types (name) VALUES ('login')
  ON CONFLICT (lower(name)) DO UPDATE SET name = EXCLUDED.name;

INSERT INTO event_types (name) VALUES ('login')
  ON CONFLICT (name) DO NOTHING RETURNING id;

INSERT INTO account_roles (account_id, role_id) VALUES (1, 2)
  ON CONFLICT (account_id, role_id)
  DO UPDATE SET account_id = EXCLUDED.account_id, role_id = EXCLUDED.role_id;

UPDATE batches SET total_rows = (total_rows), state = state WHERE id = 1;
UPDATE batches SET total_rows = total_rows, state = 'done' WHERE id = 1;
UPDATE batches SET total_rows = total_rows + 1 WHERE id = 1;
UPDATE batches SET total_rows = incoming.total_rows
  FROM incoming WHERE batches.id = incoming.id;

UPDATE batches AS b SET total_rows = b.total_rows WHERE id = 1;
UPDATE public.batches SET total_rows = public.batches.total_rows WHERE id = 1;
UPDATE batches AS b SET (total_rows, state) = (b.total_rows, state) WHERE id = 1;
UPDATE batches SET (total_rows, state) = (total_rows, 'done') WHERE id = 1;

INSERT INTO event_types (name) VALUES ('login')
  ON CONFLICT (name) DO UPDATE SET NAME = EXCLUDED.name;

INSERT INTO event_types (name, "Name") VALUES ('login', 'Login')
  ON CONFLICT (name) DO UPDATE SET "Name" = EXCLUDED."Name";

INSERT INTO event_types ("Name") VALUES ('login')
  ON CONFLICT ("Name") DO UPDATE SET "Name" = EXCLUDED."Name";

INSERT INTO account_roles (account_id, role_id) VALUES (1, 2)
  ON CONFLICT (account_id, role_id)
  DO UPDATE SET (account_id, role_id) = (EXCLUDED.account_id, EXCLUDED.role_id);

INSERT INTO account_roles (account_id, role_id) VALUES (1, 2)
  ON CONFLICT (account_id, role_id)
  DO UPDATE SET (account_id, role_id) = ROW(EXCLUDED.account_id, 3);

UPDATE batches SET (total_rows, state) = ROW(total_rows, state) WHERE id = 1;
UPDATE batches SET (total_rows, state) = ROW(total_rows + 1, state) WHERE id = 1;
