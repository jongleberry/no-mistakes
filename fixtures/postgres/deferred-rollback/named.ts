import { query as direct } from "@synthetic/store";
import { query as indirect } from "./index";
import { rolledBack } from "@synthetic/testing";
import { query as foreign } from "./foreign";

export async function helpers() {
  await rolledBack(async () => {
    await direct({ text: "EXPLAIN ANALYZE UPDATE orders SET active = true" });
    await indirect({ text: "EXPLAIN ANALYZE UPDATE orders SET active = true" });
    await direct("EXPLAIN ANALYZE DELETE FROM orders");
    await indirect("EXPLAIN ANALYZE DELETE FROM orders");
  });
}

export async function transactions() {
  await direct({ text: "BEGIN" });
  try {
    await direct({ text: "EXPLAIN ANALYZE UPDATE orders SET active = true" });
    await direct("EXPLAIN ANALYZE DELETE FROM orders");
  } finally {
    await direct({ text: "ROLLBACK" });
  }
  await indirect({ text: "BEGIN" });
  try {
    await indirect({ text: "EXPLAIN ANALYZE UPDATE orders SET active = true" });
    await indirect("EXPLAIN ANALYZE DELETE FROM orders");
  } finally {
    await indirect({ text: "ROLLBACK" });
  }
}

export async function committed() {
  await rolledBack(async () => {
    await indirect("EXPLAIN ANALYZE DELETE FROM orders");
    await indirect("COMMIT");
  });
}

export async function unrelated() {
  await foreign("BEGIN");
  try {
    await indirect("EXPLAIN ANALYZE DELETE FROM orders");
    await foreign("EXPLAIN ANALYZE DELETE FROM orders");
  } finally {
    await foreign("ROLLBACK");
  }
}
