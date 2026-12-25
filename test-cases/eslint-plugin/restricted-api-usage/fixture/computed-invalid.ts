import { CONFIGURED } from "./names";

let later = "left-pad";
var legacy = "left-pad";
const fromEnv = process.env.DRIVER;
const either = fromEnv ? "pg" : "postgres";
const paths = { pad: "left-pad" };
const { picked } = paths;
declare const ambient: string;
const loop: string = loop + "x";

export async function load(p: string, names: string[], tag: (parts: TemplateStringsArray) => string) {
  await import(p);
  require(`./${p}`);
  await import(CONFIGURED);
  require(later);
  require(legacy);
  await import(fromEnv);
  await import(either);
  require(paths.pad);
  require(picked);
  require(ambient);
  require(loop);
  require("./" + p);
  require(p || "left-pad");
  await import(tag`left-pad`);
  require(...names);
  (0, require)(p);
  require?.(p);
  for (const name of names) await import(name);
  await import(new URL(p, import.meta.url).href);
  await import(await pick());
  require(1);
}
