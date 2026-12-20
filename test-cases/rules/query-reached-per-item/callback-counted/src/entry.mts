import { write } from "@fixture/store";
import { run as bounded } from "./pages.mjs";

async function run(count: number, step: (page: number) => Promise<void>) {
  for (let page = 0; page < count; page++) {
    await step(page);
  }
}

export async function sweep(count: number) {
  await bounded(async page => write(String(page)));
  await run(count, async page => write(String(page)));
}
