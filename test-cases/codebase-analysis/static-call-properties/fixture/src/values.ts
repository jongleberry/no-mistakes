import { IMPORTED, KEYS } from "./keys";
import * as keys from "./keys";
const { DESTRUCTURED } = require("./keys");

const first = "chained";
const second = first;
const cast = "cast" as const;
let mutable = "mutable";
const count = 3;
const key = "shorthand";

export function build(parameter: string) {
  return [
    new Setting({ key }),
    new Setting({ key: second }),
    new Setting({ key: cast }),
    new Setting({ key: ("wrapped" satisfies string)! }),
    new Setting({ key: IMPORTED }),
    new Setting({ key: KEYS.upload }),
    new Setting({ key: keys.upload }),
    new Setting({ key: DESTRUCTURED }),
    new Setting({ key: mutable }),
    new Setting({ key: count }),
    new Setting({ key: parameter }),
    new Setting({ key: undeclared }),
    new Setting({ key: `id-${first}` }),
    new Setting({ key: "a" + "b" }),
    new Setting({ key: null }),
  ];
}

const {
  default: { DEFAULTED },
} = require("./keys");
const {
  group: { GROUPED },
} = require("./keys");

export const nested = [new Setting({ key: DEFAULTED }), new Setting({ key: GROUPED })];
