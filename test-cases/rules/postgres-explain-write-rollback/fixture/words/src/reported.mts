import { write } from "@example/db";

export async function probe(values: string[]) {
  await write(`EXPLAIN ANALYZE INSERT INTO events (id) VALUES ${values.join(", ")}`);
  await write(`/* probe */ EXPLAIN ANALYZE INSERT INTO events (id) VALUES ${values.join(", ")}`);
  await write(`ANALYZE events; EXPLAIN ANALYZE INSERT INTO events (id) VALUES ${values.join(", ")}`);
  await write(`SELECT (; -- next\nEXPLAIN ANALYZE DELETE FROM events`);
  await write(`SELECT 'unterminated EXPLAIN`);
  await write(`SELECT explain, 'unterminated`);
}
