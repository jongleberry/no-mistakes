SELECT r.record_id FROM records r JOIN visibility v USING (record_id);
SELECT r.record_id FROM visibility v INNER JOIN records r USING ("record_id", tenant_id);
SELECT r.record_id FROM records r LEFT JOIN visibility v USING (record_id);
SELECT r.record_id FROM records r JOIN visibility v USING (tenant_id);
SELECT r.record_id FROM records r JOIN other o USING (record_id);
SELECT r.record_id FROM records r JOIN tenants o ON r.tenant_id = o.tenant_id JOIN visibility v USING (record_id);
SELECT r.record_id FROM records r JOIN visibility v ON r.record_id = v.record_id;
SELECT r.record_id FROM records r, other o JOIN visibility v USING (record_id);
