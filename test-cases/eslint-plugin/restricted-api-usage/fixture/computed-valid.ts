const NAME = "node:path";
const DIR = "./locales";
const VERSION = 2;

export async function load() {
  await import(NAME);
  await import("./locales/en");
  await import(`./locales/de`);
  await import(DIR + "/fr");
  await import(`${DIR}/it`);
  require("./migrations/v" + VERSION);
  require(NAME);
}

export function injected(require: (id: string) => unknown, id: string) {
  return require(id);
}

export const loader = { require: (id: string) => id, run: (id: string) => loader.require(id) };
