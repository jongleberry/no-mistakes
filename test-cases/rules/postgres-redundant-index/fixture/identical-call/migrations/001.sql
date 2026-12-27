CREATE TABLE public.orders (id int);
CREATE TABLE items (id int, code int);
CALL migrate();
