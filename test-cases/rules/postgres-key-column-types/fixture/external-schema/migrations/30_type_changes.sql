CREATE TABLE completed (id uuid PRIMARY KEY);
ALTER TABLE completed ALTER COLUMN id TYPE missing_id;
ALTER TABLE completed ALTER COLUMN id TYPE uuid;

CREATE TABLE members (id uuid, origin text, PRIMARY KEY (id, origin));
ALTER TABLE members ALTER COLUMN id TYPE missing_id;
