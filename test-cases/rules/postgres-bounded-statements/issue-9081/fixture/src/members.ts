import { query } from "./db";

type Filter = { ids?: string[]; handles?: string[]; city?: string };

export function findMembers({ ids, handles }: Filter) {
  const arms: string[] = [];
  const values: unknown[] = [];
  values.push(ids ?? []);
  arms.push("id = ANY($1)");
  values.push(handles ?? []);
  arms.push("LOWER(handle) = ANY($2::text[])");
  return query(`SELECT id FROM members WHERE ${arms.join(" OR ")}`, values);
}

export function findMembersOrCity({ ids, city }: Filter) {
  const arms: string[] = [];
  const values: unknown[] = [];
  values.push(ids ?? []);
  arms.push("id = ANY($1)");
  values.push(city);
  arms.push("LOWER(city) = $2");
  return query(`SELECT id FROM members WHERE ${arms.join(" OR ")}`, values);
}
