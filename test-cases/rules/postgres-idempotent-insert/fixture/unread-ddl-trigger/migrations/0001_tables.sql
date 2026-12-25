CREATE FUNCTION touch_note() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN NEW.note := 'touched'; RETURN NEW; END $$;
CREATE TABLE orders (id bigint PRIMARY KEY, title text, note text);
CREATE TABLE prices (id bigint PRIMARY KEY, title text, note text);
CREATE TRIGGER orders_touch BEFORE INSERT ON orders FOR EACH ROW EXECUTE FUNCTION touch_note();
CREATE TRIGGER prices_touch BEFORE INSERT ON prices FOR EACH ROW EXECUTE FUNCTION touch_note();
