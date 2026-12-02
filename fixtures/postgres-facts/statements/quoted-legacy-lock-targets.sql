SELECT id FROM "Accounts" WHERE id = 1 FOR UPDATE OF "Accounts";
SELECT id FROM public."Accounts" WHERE id = 1 FOR UPDATE OF "Accounts";
SELECT id FROM public."Accounts" AS "Current" WHERE id = 1 FOR UPDATE OF "Current";
SELECT id FROM "Accounts" WHERE id = 1 FOR UPDATE OF accounts;
