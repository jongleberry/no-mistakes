CREATE TABLE source_table (id int PRIMARY KEY, payload text);
CREATE INDEX source_payload_idx ON source_table (payload);
COMMENT ON INDEX source_payload_idx IS 'ordinary index comment';
COMMENT ON INDEX source_table_pkey IS 'primary index comment';

CREATE TABLE without_comments (LIKE source_table INCLUDING INDEXES);
CREATE TABLE with_comments (LIKE source_table INCLUDING INDEXES INCLUDING COMMENTS);
CREATE TABLE excluding_comments (LIKE source_table INCLUDING ALL EXCLUDING COMMENTS);

CREATE TABLE comment_root (id int) PARTITION BY RANGE (id);
CREATE INDEX parent_id_idx ON comment_root (id);
COMMENT ON INDEX parent_id_idx IS 'partitioned index comment';
CREATE TABLE fresh_partition PARTITION OF comment_root FOR VALUES FROM (0) TO (10);
CREATE TABLE attached_partition (id int);
ALTER TABLE comment_root ATTACH PARTITION attached_partition FOR VALUES FROM (10) TO (20);
CREATE TABLE existing_partition (id int);
CREATE INDEX existing_index ON existing_partition (id);
COMMENT ON INDEX existing_index IS 'existing index comment';
ALTER TABLE comment_root ATTACH PARTITION existing_partition FOR VALUES FROM (20) TO (30);
