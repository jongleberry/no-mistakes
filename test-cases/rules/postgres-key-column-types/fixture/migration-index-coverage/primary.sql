CREATE TABLE archive AS SELECT 'archived'::text AS id;
ALTER TABLE archive ADD PRIMARY KEY (id);
