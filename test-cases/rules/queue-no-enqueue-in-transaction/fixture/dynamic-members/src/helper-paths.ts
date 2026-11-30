import { enqueue } from "@sample/jobs";
import { beginTransaction } from "@sample/transactions";
import { send } from "./cycle";

declare function register(value: unknown): void;

function invoke(callback: typeof enqueue) {
  return callback("job");
}

function sendThroughCycle() {
  send("job");
}

function registerBoundPublisher() {
  register(invoke.bind(undefined, enqueue));
}

export async function useHelpers() {
  const tx = await beginTransaction();
  sendThroughCycle();
  registerBoundPublisher();
  await tx.commit();
}
