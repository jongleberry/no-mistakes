-- Compliant control: DO NOTHING on accounts (BEFORE UPDATE/DELETE triggers do not fire).
INSERT INTO accounts (id, email)
VALUES ('00000000-0000-0000-0000-000000000001', 'control@example.com')
ON CONFLICT (id) DO NOTHING;

-- Finding 1 (catalog trigger): DO UPDATE on accounts re-fires trigger_accounts_touch.
INSERT INTO accounts (id, email)
VALUES ('00000000-0000-0000-0000-000000000001', 'updated@example.com')
ON CONFLICT (id) DO UPDATE SET email = EXCLUDED.email;

-- Finding 2 (catalog generated arbiter): DO UPDATE assigns total_cents behind generated total_is_even.
INSERT INTO orders (id, payload, account_id, total_cents)
VALUES (
  '00000000-0000-0000-0000-000000000002',
  ROW(1),
  '00000000-0000-0000-0000-000000000001',
  100
)
ON CONFLICT (total_is_even) DO UPDATE SET total_cents = EXCLUDED.total_cents;
