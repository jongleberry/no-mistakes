import { query } from "@example/db";

export async function boundedReads() {
  await query(`SELECT v.id FROM v_plain v JOIN items root ON root.id = v.id WHERE v.id = ANY($1::uuid[])`);
  await query(`SELECT v.id FROM v_plain v JOIN items root ON root.id = v.root_id WHERE v.id = ANY($1::uuid[])`);
  await query(`SELECT v.id FROM v_plain v JOIN items root ON root.id = COALESCE(v.root_id, v.id) WHERE v.id = ANY($1::uuid[])`);
  await query(`SELECT v.id FROM v_sub v JOIN items root ON root.id = v.id WHERE v.id = ANY($1::uuid[])`);
  await query(`SELECT v.id FROM v_sub v JOIN items root ON root.id = v.root_id WHERE v.id = ANY($1::uuid[])`);
  await query(`SELECT v.id FROM v_sub v JOIN items root ON root.id = COALESCE(v.root_id, v.id) WHERE v.id = ANY($1::uuid[])`);
  await query(`SELECT v.id FROM v_join v JOIN items root ON root.id = v.id WHERE v.id = ANY($1::uuid[])`);
  await query(`SELECT v.id FROM v_join v JOIN items root ON root.id = v.root_id WHERE v.id = ANY($1::uuid[])`);
  await query(`SELECT v.id FROM v_join v JOIN items root ON root.id = COALESCE(v.root_id, v.id) WHERE v.id = ANY($1::uuid[])`);
  await query(`SELECT v.id FROM v_left v JOIN items root ON root.id = v.id WHERE v.id = ANY($1::uuid[])`);
  await query(`SELECT v.id FROM v_left v JOIN items root ON root.id = v.root_id WHERE v.id = ANY($1::uuid[])`);
  await query(`SELECT v.id FROM v_left v JOIN items root ON root.id = COALESCE(v.root_id, v.id) WHERE v.id = ANY($1::uuid[])`);
  await query(`SELECT v.id FROM v_join_column v JOIN items root ON root.id = v.root_id WHERE v.id = ANY($1::uuid[])`);
  await query(`SELECT v.id FROM v_left_column v JOIN items root ON root.id = v.root_id WHERE v.id = ANY($1::uuid[])`);
  await query(`SELECT v.id FROM v_partitioned v JOIN items root ON root.id = v.root_id WHERE v.id = ANY($1::uuid[])`);
  await query(`SELECT v.id FROM v_computed v JOIN items root ON root.id = v.root_id WHERE v.id = ANY($1::uuid[])`);
  await query(`SELECT v.id FROM v_chain v JOIN items root ON root.id = v.root_id WHERE v.id = ANY($1::uuid[])`);
  await query(`SELECT v.id FROM v_composite v JOIN items root ON root.id = v.root_id WHERE v.tenant = $1 AND v.id = ANY($2::uuid[])`);
  await query(`SELECT i.id FROM items i WHERE i.id = $1 AND i.root_id IN (SELECT v.root_id FROM v_join v JOIN items root ON root.id = v.root_id WHERE v.id = i.id)`);
  await query(`SELECT v.key FROM v_slug_join v JOIN items root ON root.id = v.root_id WHERE LOWER(v.key) = $1`);
  await query(`SELECT v.id FROM v_self_join_aliased_base_key v JOIN items root ON root.id = v.root_id WHERE v.id = ANY($1::uuid[])`);
}
