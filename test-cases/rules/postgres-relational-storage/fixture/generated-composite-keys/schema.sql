CREATE TABLE owners (id uuid PRIMARY KEY DEFAULT uuidv7());

-- The table from issue #8919: parent_id refers to a row, but only has a generator.
CREATE TABLE links (
  owner_id uuid NOT NULL,
  parent_id uuid NOT NULL DEFAULT uuidv7(),
  PRIMARY KEY (owner_id, parent_id)
);

-- The same shape with the other recognized generator.
CREATE TABLE random_links (
  owner_id uuid REFERENCES owners (id),
  parent_id uuid DEFAULT gen_random_uuid(),
  PRIMARY KEY (owner_id, parent_id)
);

-- A generated member with a foreign key is backed.
CREATE TABLE backed_links (
  owner_id uuid REFERENCES owners (id),
  parent_id uuid DEFAULT uuidv7() REFERENCES owners (id),
  PRIMARY KEY (owner_id, parent_id)
);

-- The row's own id: the schema cannot tell it from a reference, so it needs a review.
CREATE TABLE events (
  id uuid DEFAULT uuidv7(),
  created_at timestamptz,
  PRIMARY KEY (id, created_at)
);

-- An identity number is never a reference.
CREATE TABLE numbered_links (
  owner_id uuid REFERENCES owners (id),
  number bigint GENERATED ALWAYS AS IDENTITY,
  PRIMARY KEY (owner_id, number)
);

-- A sole primary key is not covered by this option.
CREATE TABLE sole_keys (
  id uuid PRIMARY KEY DEFAULT gen_random_uuid()
);
