CREATE TABLE public.single_member (id member_key);
CREATE TABLE public.consistent (owner_id member_key, payer_id "member_key");
CREATE TABLE public.qualified (owner_id public.member_key, payer_id member_key);
CREATE TABLE public.separate (owner_id member_key); ALTER TABLE public.separate ADD COLUMN payer_id member_key;
