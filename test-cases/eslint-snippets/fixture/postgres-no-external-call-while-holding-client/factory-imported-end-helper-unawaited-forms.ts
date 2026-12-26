import { beginTransaction } from "./db";
import { finalize } from "./finalize";
import { send } from "vendor-sdk";

declare function wrap(value: unknown): Promise<void>;

export async function voidFinalize() {
  await using query = await beginTransaction();
  void finalize(query);
  await send();
}

export async function storedPromiseFinalize() {
  await using query = await beginTransaction();
  const pending = finalize(query);
  void pending;
  await send();
}

export async function unawaitedThenFinalize() {
  await using query = await beginTransaction();
  finalize(query).then(() => {});
  await send();
}

export async function wrappedUnawaitedFinalize() {
  await using query = await beginTransaction();
  await wrap(finalize(query));
  await send();
}

export async function promiseAllWithFinalize() {
  await using query = await beginTransaction();
  await Promise.all([finalize(query)]);
  await send();
}
