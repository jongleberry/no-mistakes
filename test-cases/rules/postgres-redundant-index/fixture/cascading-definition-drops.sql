DROP DOMAIN old_status RESTRICT;
DROP OPERATOR CLASS old_status_ops USING btree RESTRICT;
DROP OPERATOR FAMILY old_status_family USING btree RESTRICT;
DROP DOMAIN status CASCADE;
DROP OPERATOR CLASS status_ops USING btree CASCADE;
DROP OPERATOR FAMILY status_family USING btree CASCADE;
DROP OPERATOR public.+ (integer, integer) RESTRICT;
DROP OPERATOR public.+ (integer, integer) CASCADE;
