import { transaction } from "@sample/database";
import { enqueue } from "@sample/jobs";
import { beginTransaction } from "@sample/transactions";

export function write(key: "send" | "clean") {
  const callbacks = { send: enqueue, clean: () => "clean" };
  return transaction("write", () => {
    Array.from(["job"], ({ send: enqueue, clean: callbacks.clean })[key]);
    JSON.stringify(["job"], callbacks[key]);
    Array.from(["job"], () => "clean");
    Array.from(["job"], key === "send" ? enqueue : callbacks[key]);
    Array.from(["job"], callbacks.clean || callbacks[key]);
    Array.from(["job"], (callbacks.clean, callbacks[key]));
    Array.from(["job"], ({ group: callbacks })[key].clean);
  });
}

function inspectJobs(key: "send" | "clean") {
  const callbacks = { send: enqueue, clean: () => "clean" };
  return JSON.stringify(["job"], callbacks[key]);
}

export async function writeWithHandle(key: "send" | "clean") {
  const tx = await beginTransaction();
  inspectJobs(key);
  await tx.commit();
}

function executeJob(key: "send" | "clean") {
  const executors = { send: () => enqueue("job"), clean: () => "clean" };
  return new Promise(executors[key]);
}

export async function runWithHandle(key: "send" | "clean") {
  const tx = await beginTransaction();
  executeJob(key);
  await tx.commit();
}

function invoke(callback: (id: string) => unknown) {
  return callback("job");
}

function arrangePublish() {
  const publish = invoke.bind(undefined, enqueue);
  publish();
}

function arrangeFormatting() {
  const format = invoke.bind(undefined, (id: string) => id);
  format();
}

function recursiveFormatter(id: string, attempts: number): string {
  return attempts > 0 ? recursiveFormatter(id, attempts - 1) : id;
}

export async function arrangeWithHandle() {
  const tx = await beginTransaction();
  arrangePublish();
  arrangeFormatting();
  recursiveFormatter("job", 1);
  await tx.commit();
}

declare function register(callback: typeof enqueue): void;

export async function passPublisherFromInlineCallbacks() {
  const tx = await beginTransaction();
  Array.from(["job"], () => register(enqueue));
  new Promise<void>(() => register(enqueue));
  Array.from(["job"], () => JSON.stringify(enqueue, undefined));
  await tx.commit();
}
