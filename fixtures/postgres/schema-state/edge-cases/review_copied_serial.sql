CREATE TABLE serial_source (id serial);
CREATE TABLE serial_copy (LIKE serial_source INCLUDING DEFAULTS);
CREATE TABLE serial_plain (LIKE serial_source EXCLUDING DEFAULTS);
ALTER TABLE serial_plain ALTER COLUMN id SET DEFAULT 10;
DROP TABLE serial_source CASCADE;
