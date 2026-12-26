import { beginTransaction } from "./db";
import { finalize } from "./other/finalize";
import { send } from "vendor-sdk";

export async function handle() {
  await using query = await beginTransaction();
  await finalize(query);
  await send();
}
