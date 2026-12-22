CREATE TABLE topics (
  id uuid PRIMARY KEY
);

CREATE TABLE feeds (
  id uuid PRIMARY KEY
);

CREATE TABLE authors (
  id uuid PRIMARY KEY
);

CREATE TABLE valid_num_nonnulls (
  id uuid PRIMARY KEY,
  topic_id uuid REFERENCES topics (id),
  feed_id uuid REFERENCES feeds (id),
  target_id uuid GENERATED ALWAYS AS (COALESCE(topic_id, feed_id)) STORED,
  unlisted_target_id uuid GENERATED ALWAYS AS (COALESCE(topic_id, feed_id)) STORED,
  CHECK (num_nonnulls(topic_id, feed_id) = 1)
);

CREATE TABLE valid_num_nulls (
  id uuid PRIMARY KEY,
  topic_id uuid REFERENCES topics (id),
  feed_id uuid REFERENCES feeds (id),
  author_id uuid REFERENCES authors (id),
  target_id uuid GENERATED ALWAYS AS (COALESCE(topic_id, feed_id, author_id)) STORED,
  CHECK (num_nulls(topic_id, feed_id, author_id) = 2)
);

CREATE TABLE valid_xor (
  id uuid PRIMARY KEY,
  topic_id uuid REFERENCES topics (id),
  feed_id uuid REFERENCES feeds (id),
  target_id uuid GENERATED ALWAYS AS (COALESCE(topic_id, feed_id)) STORED,
  CHECK ((topic_id IS NOT NULL) <> (feed_id IS NOT NULL))
);

CREATE TABLE valid_or_branches (
  id uuid PRIMARY KEY,
  topic_id uuid REFERENCES topics (id),
  feed_id uuid REFERENCES feeds (id),
  target_id uuid GENERATED ALWAYS AS (COALESCE(topic_id, feed_id)) STORED,
  CHECK ((topic_id IS NOT NULL AND feed_id IS NULL) OR (topic_id IS NULL AND feed_id IS NOT NULL))
);

CREATE TABLE miss_no_check (
  id uuid PRIMARY KEY,
  topic_id uuid REFERENCES topics (id),
  feed_id uuid REFERENCES feeds (id),
  target_id uuid GENERATED ALWAYS AS (COALESCE(topic_id, feed_id)) STORED
);

CREATE TABLE miss_unvalidated_check (
  id uuid PRIMARY KEY,
  topic_id uuid REFERENCES topics (id),
  feed_id uuid REFERENCES feeds (id),
  target_id uuid GENERATED ALWAYS AS (COALESCE(topic_id, feed_id)) STORED
);

ALTER TABLE miss_unvalidated_check
  ADD CONSTRAINT miss_unvalidated_check_one CHECK (num_nonnulls(topic_id, feed_id) = 1) NOT VALID;

CREATE TABLE miss_no_fk (
  id uuid PRIMARY KEY,
  topic_id uuid REFERENCES topics (id),
  orphan_id uuid,
  target_id uuid GENERATED ALWAYS AS (COALESCE(topic_id, orphan_id)) STORED,
  CHECK (num_nonnulls(topic_id, orphan_id) = 1)
);

CREATE TABLE miss_both (
  id uuid PRIMARY KEY,
  orphan_a uuid,
  orphan_b uuid,
  target_id uuid GENERATED ALWAYS AS (COALESCE(orphan_a, orphan_b)) STORED
);

CREATE TABLE miss_unrecognized (
  id uuid PRIMARY KEY,
  topic_id uuid REFERENCES topics (id),
  feed_id uuid REFERENCES feeds (id),
  target_id uuid GENERATED ALWAYS AS (COALESCE(topic_id, feed_id, '00000000-0000-0000-0000-000000000000'::uuid)) STORED,
  CHECK (num_nonnulls(topic_id, feed_id) = 1)
);
