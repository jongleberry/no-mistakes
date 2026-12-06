CREATE SCHEMA hash_ddl;
CREATE TABLE hash_ddl.hash_root (id int PRIMARY KEY) PARTITION BY HASH (id);
CREATE TABLE hash_ddl.reverse_child (id int NOT NULL);
CREATE TABLE hash_ddl.native_child (id int NOT NULL);
CREATE TABLE hash_ddl.radix_child (id int NOT NULL);
ALTER TABLE hash_ddl.hash_root ATTACH PARTITION hash_ddl.reverse_child
    FOR VALUES WITH (REMAINDER 0, MODULUS 4);
ALTER TABLE hash_ddl.hash_root ATTACH PARTITION hash_ddl.native_child
    FOR VALUES WITH (MODULUS 4, REMAINDER 1);
ALTER TABLE hash_ddl.hash_root ATTACH PARTITION hash_ddl.radix_child
    FOR VALUES WITH (REMAINDER 0b10, MODULUS 0x4);
