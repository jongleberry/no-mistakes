CREATE TABLE linked_accounts (
  github_user_id text
);

CREATE TABLE github_accounts (
  github_user_id text
);

ALTER TABLE github_accounts ADD UNIQUE (github_user_id);
ALTER TABLE linked_accounts ADD CONSTRAINT fk FOREIGN KEY (github_user_id) REFERENCES github_accounts (github_user_id);
