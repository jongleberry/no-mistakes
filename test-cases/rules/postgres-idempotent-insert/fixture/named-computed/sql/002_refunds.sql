INSERT INTO refunds (id, cents) VALUES ($1, $2)
ON CONFLICT ON CONSTRAINT refunds_pkey DO UPDATE SET cents = -EXCLUDED.cents;
INSERT INTO refunds (id, cents) VALUES ($1, $2)
ON CONFLICT ON CONSTRAINT refunds_pkey DO UPDATE SET cents = EXCLUDED.cents;
INSERT INTO refunds (id, reason) VALUES ($1, $2)
ON CONFLICT (id) DO UPDATE SET reason = trim(EXCLUDED.reason, '-');
