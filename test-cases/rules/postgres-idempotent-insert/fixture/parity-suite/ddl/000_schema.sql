CREATE FUNCTION fn_audit_note() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
  RETURN NEW;
END
$$;

CREATE FUNCTION fn_stamp_updated_at() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
  NEW.updated_at := now();
  RETURN NEW;
END
$$;

CREATE FUNCTION fn_timeline_guard() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
  RETURN NEW;
END
$$;

CREATE FUNCTION "AuditOrderInsert"() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
  RETURN NEW;
END
$$;

CREATE FUNCTION "TouchOrderItems"() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
  RETURN NEW;
END
$$;

CREATE TABLE quiet_items (
  id integer PRIMARY KEY,
  label text NOT NULL
);

CREATE TABLE timeline_items (
  id integer PRIMARY KEY,
  payload text NOT NULL
);

CREATE TABLE ledger_entries (
  id integer PRIMARY KEY,
  raw_code integer NOT NULL,
  derived_key integer GENERATED ALWAYS AS (raw_code + 10) STORED UNIQUE,
  attempt_count integer NOT NULL DEFAULT 0,
  note text NOT NULL DEFAULT '',
  updated_at timestamptz NOT NULL DEFAULT now()
);

CREATE TRIGGER ledger_after_note_touch AFTER UPDATE OF note ON ledger_entries
  FOR EACH ROW EXECUTE FUNCTION fn_audit_note();

CREATE TRIGGER ledger_stamp_updated_at BEFORE UPDATE ON ledger_entries
  FOR EACH ROW EXECUTE FUNCTION fn_stamp_updated_at();

CREATE TABLE "Order Items" (
  "Id" integer PRIMARY KEY,
  "RawValue" integer NOT NULL,
  "Memo" text NOT NULL DEFAULT ''
);

CREATE TRIGGER "OrderItemsTouch" BEFORE INSERT ON "Order Items"
  FOR EACH ROW EXECUTE FUNCTION "AuditOrderInsert"();

CREATE TRIGGER "OrderItemsSafeStamp" BEFORE UPDATE ON "Order Items"
  FOR EACH ROW EXECUTE FUNCTION "TouchOrderItems"();

CREATE TABLE "Quoted Ledger" (
  "Id" integer PRIMARY KEY,
  "RawValue" integer NOT NULL,
  "DerivedKey" integer GENERATED ALWAYS AS ("RawValue" * 2) STORED UNIQUE,
  "Memo" text NOT NULL DEFAULT ''
);
