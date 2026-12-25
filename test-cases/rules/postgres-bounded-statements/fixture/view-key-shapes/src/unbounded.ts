import { query } from "@example/db";

export async function unboundedReads() {
  await query(`SELECT v.id FROM v_sub v JOIN items root ON root.id = v.root_id`);
  await query(`SELECT v.id FROM v_join v JOIN items root ON root.id = v.root_id`);
  await query(`SELECT v.id FROM v_left_column v JOIN items root ON root.id = v.root_id`);
  await query(`SELECT v.id FROM v_computed v JOIN items root ON root.id = v.root_id`);
  await query(`SELECT v.id FROM v_sub v JOIN tags root ON root.item_id = v.root_id WHERE v.id = ANY($1::uuid[])`);
  await query(`SELECT v.id FROM v_join v JOIN tags root ON root.item_id = v.root_id WHERE v.id = ANY($1::uuid[])`);
  await query(`SELECT v.id FROM v_many v JOIN items root ON root.id = v.root_id WHERE v.id = ANY($1::uuid[])`);
  await query(`SELECT v.id FROM v_unnest v JOIN items root ON root.id = v.root_id WHERE v.id = ANY($1::uuid[])`);
  await query(`SELECT v.id FROM v_set_function v JOIN items root ON root.id = v.root_id WHERE v.id = ANY($1::uuid[])`);
  await query(`SELECT v.id FROM v_unknown v JOIN items root ON root.id = v.root_id WHERE v.id = ANY($1::uuid[])`);
  await query(`SELECT v.id FROM v_aggregate v JOIN items root ON root.id = v.root_id WHERE v.id = ANY($1::uuid[])`);
  await query(`SELECT v.id FROM v_cross v JOIN items root ON root.id = v.root_id WHERE v.id = ANY($1::uuid[])`);
  await query(`SELECT v.id FROM v_or v JOIN items root ON root.id = v.root_id WHERE v.id = ANY($1::uuid[])`);
  await query(`SELECT v.id FROM v_inherited v JOIN items root ON root.id = v.root_id WHERE v.id = ANY($1::uuid[])`);
  await query(`SELECT v.id FROM v_self_join_unaliased v JOIN items root ON root.id = v.root_id WHERE v.id = ANY($1::uuid[])`);
  await query(`SELECT v.id FROM v_self_join_aliased_base v JOIN items root ON root.id = v.root_id WHERE v.id = ANY($1::uuid[])`);
  await query(`SELECT * FROM public.v_self_join_aliased_base`);
  await query(`SELECT v.id FROM public.v_self_join_aliased_base v`);
  await query(`SELECT id FROM public.v_self_join_aliased_base WHERE root_id = $1`);
  await query(`SELECT v.id FROM public.v_self_join_aliased_base v WHERE v.id = $1`);
}
