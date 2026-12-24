import { beforeEach, expect, it } from "vitest";
import { buildForm, createFactory, css, defaults, overrides, readOptions } from "./support";

const users = [{ name: "Ada", active: true }];

let active: { name: string }[];
let backup: { theme: string };
let curried: { theme: string };
let filled: { count: number; fields: string[] };
let firstActive: { name: string };
let immediate: { theme: string };
let options: { theme: string };
let primary: { theme: string };
let sharedOptions: { theme: string };
let sharedPrimary: { theme: string };
let styles: { theme: string };
let typed: { theme: string };

beforeEach(() => {
  active = users.filter((user) => user.active).map((user) => ({ ...user }));
  primary = backup = { theme: "light" };
  curried = createFactory("theme")();
  filled = { count: 0, ...buildForm() };
  options = readOptions() ?? { theme: "light" };
  typed = { theme: "light" } satisfies { theme: string };
  firstActive = users.filter((user) => user.active).at(0)!;
  immediate = (() => defaults)();
  sharedOptions = overrides ?? defaults;
  sharedPrimary = backup = defaults;
  styles = css`light`;
});

it("changes values that the hook made, or values the rule cannot read", () => {
  active.push({ name: "Grace" }); // report
  primary.theme = "dark"; // report
  curried.theme = "dark"; // report
  filled.fields.push("name");
  options.theme = "dark";
  typed.theme = "dark";
  expect(active).toHaveLength(2);
});

it("changes values that the hook may have taken from elsewhere", () => {
  firstActive.name = "Grace"; // report
  immediate.theme = "dark"; // report
  sharedOptions.theme = "dark"; // report
  sharedPrimary.theme = "dark"; // report
  styles.theme = "dark"; // report
  expect(styles.theme).toBe("dark");
});
