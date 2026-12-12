CREATE TABLE api_keys (
  revoked_by_id uuid
);

CREATE TABLE deleted_user_identities (
  id uuid
);

ALTER TABLE deleted_user_identities ADD UNIQUE (id);
ALTER TABLE api_keys ADD CONSTRAINT fk FOREIGN KEY (revoked_by_id) REFERENCES deleted_user_identities (id);
