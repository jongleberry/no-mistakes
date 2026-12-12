CREATE SEQUENCE loom.cloth_numbers;
ALTER TABLE ONLY loom.cloth ALTER COLUMN id SET DEFAULT nextval('loom.cloth_numbers'::regclass);
DROP SEQUENCE loom.cloth_numbers CASCADE;
