CREATE TABLE items (code int);
CREATE INDEX items_a ON public.items (code);
CREATE TABLE app.items (code int);
CREATE TABLE app.in_app (id int PRIMARY KEY, code int);
