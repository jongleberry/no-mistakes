import { sql } from "@example/db";

export const createRef = sql`CREATE TABLE child (id int REFERENCES items (id), t int, FOREIGN KEY (t) REFERENCES tags (id))`;
export const alterRef = sql`ALTER TABLE child ADD COLUMN n int REFERENCES items (id), ADD CONSTRAINT c FOREIGN KEY (n) REFERENCES tags (id)`;
export const like = sql`CREATE TABLE copied (LIKE items)`;
export const partition = sql`CREATE TABLE copied PARTITION OF items FOR VALUES IN (1)`;
export const copyOut = sql`COPY items TO STDOUT`;
export const copyIn = sql`COPY items FROM STDIN`;
export const index = sql`CREATE INDEX ON items (id)`;
export const view = sql`CREATE VIEW v AS SELECT * FROM items`;
export const refresh = sql`REFRESH MATERIALIZED VIEW items`;
export const grant = sql`GRANT SELECT ON items TO reader`;
export const comment = sql`COMMENT ON TABLE items IS 'x'`;
export const trigger = sql`CREATE TRIGGER t BEFORE UPDATE ON items FOR EACH ROW EXECUTE FUNCTION f()`;
export const vacuum = sql`VACUUM items`;
export const analyzeTable = sql`ANALYZE items`;
export const session = sql`SET LOCAL statement_timeout = 100`;
export const begin = sql`BEGIN`;
