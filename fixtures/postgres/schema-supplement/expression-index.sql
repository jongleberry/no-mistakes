CREATE SCHEMA s1539;
CREATE TABLE s1539.contacts (
  account_id uuid NOT NULL,
  email text NOT NULL,
  PRIMARY KEY (account_id, email)
);
CREATE UNIQUE INDEX idx_contacts__account_email_lower ON s1539.contacts (account_id, lower(email));
