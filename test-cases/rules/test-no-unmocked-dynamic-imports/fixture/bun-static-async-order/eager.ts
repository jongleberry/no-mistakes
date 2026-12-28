import { load } from "./lazy";
async function start() {
  await Promise.resolve();
  await load();
}
export const middle = start();
