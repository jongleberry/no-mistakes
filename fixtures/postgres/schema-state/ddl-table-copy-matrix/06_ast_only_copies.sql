CREATE SCHEMA copy_fallback;
CREATE TABLE copy_fallback.template (id integer PRIMARY KEY, payload text DEFAULT 'kept');
CREATE TABLE copy_fallback.with_defaults (LIKE copy_fallback.template INCLUDING DEFAULTS);
CREATE TABLE copy_fallback.without_defaults (LIKE copy_fallback.template EXCLUDING DEFAULTS);
