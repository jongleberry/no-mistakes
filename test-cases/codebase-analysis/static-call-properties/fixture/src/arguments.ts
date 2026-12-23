import options from "./options";
import * as presets from "./presets";

const local = { key: "not a literal at the call" };

export const all = [
  new Setting(),
  new Setting,
  new Setting(local),
  new Setting("name"),
  new Setting(options),
  new Setting(presets.upload),
  new Setting(...args),
  new Setting(({ key: "parenthesized" }) as const),
];

define("first", { key: "second-argument" });
define(...args, { key: "after-spread-argument" });
define("first");
define({ key: "first-argument" });
