DELETE FROM accounts a WHERE a.id IN (
    SELECT id FROM pg_catalog.pg_namespace AS n(id, name, owner_id, acl) LIMIT 1
);
DELETE FROM accounts a WHERE a.id IN (
    SELECT id FROM pg_catalog.pg_namespace AS n(namespace_oid, name, owner_id, acl) LIMIT 1
);
