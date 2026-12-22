import { beginTransaction } from "@example/db";
import { claim } from "./chain";

export async function run(first: string, second: string) {
  await using transaction = await beginTransaction();

  // Both calls reach the same unreadable statement.
  await claim(transaction, first);
  await claim(transaction, second);
}
