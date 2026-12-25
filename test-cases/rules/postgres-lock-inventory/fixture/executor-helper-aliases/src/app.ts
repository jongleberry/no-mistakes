import { beginTransaction } from "@example/db";
import * as account from "./helpers";


const load = async (client) => {
  return account.readWithOptions({ client });
};
const reserve = async (client) => {
  return account.lockWithOptions({ client });
};

function passThrough(...args) {
  return account.lock(...args);
}

export async function run() {
  await using tx = await beginTransaction();
  await account.read(tx);
  await account.lock(tx);
  await load(tx);
  await reserve(tx);
  await passThrough(tx);
}
