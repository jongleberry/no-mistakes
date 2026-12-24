import { query } from "@example/db";

export function saveName(id: string, name: string) {
  return query(`INSERT INTO users (id, name) VALUES ($1, $2) ON CONFLICT (id) DO UPDATE SET name = trim(EXCLUDED.name)`, [id, name]);
}

export function countVisit(id: string) {
  return query(`INSERT INTO users (id) VALUES ($1) ON CONFLICT (id) DO UPDATE SET visits = users.visits + 1`, [id]);
}

export function saveGivenName(id: string, name: string) {
  return query(`INSERT INTO users (id) VALUES ($1) ON CONFLICT (id) DO UPDATE SET name = trim($2)`, [id, name]);
}
