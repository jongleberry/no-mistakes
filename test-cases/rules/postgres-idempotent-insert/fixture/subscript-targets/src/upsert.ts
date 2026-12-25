import { query } from "@example/db";

export function movingElement(position: number) {
  return query(`INSERT INTO foo (id) VALUES (1) ON CONFLICT (id) DO UPDATE SET values[${position}] = 2`);
}

export function fixedElement() {
  return query(`INSERT INTO foo (id) VALUES (1) ON CONFLICT (id) DO UPDATE SET values[1] = 2`);
}
