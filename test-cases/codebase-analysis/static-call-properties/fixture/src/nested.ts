declare const name: string;
declare const fallback: object;

const {
  default: { Setting },
} = await import("@app/settings");
const {
  default: { Setting: Renamed },
} = require("@app/settings");
const {
  default: { Setting: Fallback } = fallback,
} = require("@app/settings");
const {
  default: { Setting: Defaulted = fallback },
} = require("@app/settings");
const {
  default: { other, ...rest },
} = require("@app/settings");
const {
  ["default"]: { Setting: Quoted },
} = require("@app/settings");

// The assignment form, which every row above agrees with.
let Assigned;
({
  default: { Setting: Assigned },
} = require("@app/settings"));

// None of these is a row.
const {
  [name]: { Setting: Computed },
} = require("@app/settings");
const {
  default: [Listed],
} = require("@app/settings");
const {
  default: [{ Setting: InList }],
} = require("@app/settings");
const [{ Setting: FromList }] = require("@app/settings");
const {
  group: { Setting: Grouped },
} = require("@app/settings");
const {
  default: { Setting: Elsewhere },
} = await import("@app/other");

export const all = [
  new Setting({ key: "nested" }),
  new Renamed({ key: "renamed" }),
  new Fallback({ key: "outer-default" }),
  new Defaulted({ key: "inner-default" }),
  new rest.Setting({ key: "nested-rest" }),
  new Quoted({ key: "quoted-computed" }),
  new Assigned({ key: "assigned" }),
  new Computed({ key: "unknown-computed" }),
  new Listed({ key: "array-element" }),
  new InList({ key: "object-in-array" }),
  new FromList({ key: "array-pattern" }),
  new Grouped({ key: "other-export" }),
  new Elsewhere({ key: "other-module" }),
];
