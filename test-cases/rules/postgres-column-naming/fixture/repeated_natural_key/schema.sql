CREATE TABLE payments (
  account_number text
);

CREATE TABLE github_accounts (
  account_number text
);

ALTER TABLE github_accounts ADD UNIQUE (account_number);
ALTER TABLE payments ADD CONSTRAINT fk_account_number FOREIGN KEY (account_number) REFERENCES github_accounts (account_number);
