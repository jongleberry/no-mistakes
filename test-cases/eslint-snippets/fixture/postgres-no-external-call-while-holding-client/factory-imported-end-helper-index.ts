import { beginTransaction } from "./db";
import { finalize } from "./finalize";
import { send } from "vendor-sdk";

export async function handle() {
  await using query = await beginTransaction();
  await finalize("commit", query);
  await send();
}
