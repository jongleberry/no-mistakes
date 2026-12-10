CREATE TABLE accounts (
    id bigint NOT NULL,
    updated_at timestamptz,
    double_id bigint GENERATED ALWAYS AS (id * 2) STORED
);
CREATE TRIGGER touch_updated_at BEFORE UPDATE ON accounts
FOR EACH ROW EXECUTE FUNCTION touch_updated_at();
