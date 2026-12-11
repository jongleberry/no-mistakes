SELECT accounts.account_id, profiles.profile_id
FROM accounts JOIN profiles ON accounts.account_id = profiles.profile_id
WHERE account_id = 1 AND profile_id = 1;
