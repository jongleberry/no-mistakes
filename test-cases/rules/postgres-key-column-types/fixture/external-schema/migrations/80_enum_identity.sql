CREATE TYPE public."OrderStatus" AS ENUM ('open', 'closed');
CREATE DOMAIN public."ORDERSTATUS" AS text;
CREATE TABLE public.orders (
    enum_states public."OrderStatus"[],
    domain_states public."ORDERSTATUS"[]
);
