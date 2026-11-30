INSERT INTO orders ("Amount.count") VALUES ('{"accountId": 1}'::jsonb);
INSERT INTO orders.amount (count) VALUES ('{"accountId": 2}'::jsonb);
INSERT INTO orders ("Unique.trailing.") VALUES ('{"accountId": 3}'::jsonb);
