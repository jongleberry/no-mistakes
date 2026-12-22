import { vi } from "vitest";
import defaultIcons from "./default-icons";
import { allIcons, allIcons as renamedIcons, partialIcons } from "./icon-helpers";
import * as iconHelpers from "./icon-helpers";
import { allIcons as otherModuleIcons } from "./other-helpers";

declare const flag: boolean;
declare const dynamicModule: string;

const { allIcons: cjsIcons } = require("./icon-helpers");
const aliasIcons = allIcons;

// Allowed: configured imported helpers in direct return, spread, and const forms.
vi.mock("./icons", () => allIcons());
vi.mock("./icons", async () => await renamedIcons());
vi.mock("./icons", () => iconHelpers.allIcons());
vi.mock("./icons", () => defaultIcons());
vi.mock("./icons", () => cjsIcons());
vi.mock("./icons", () => aliasIcons());
vi.mock("./icons", () => ({
  ...allIcons(),
  Extra: vi.fn(),
}));
vi.mock("./icons", async () => ({
  ...(await allIcons()),
  Extra: vi.fn(),
}));
vi.mock("./icons", async () => {
  const base = await allIcons();
  return { ...base, Extra: vi.fn() };
});
vi.mock("./icons", () => {
  const base = allIcons();
  return base;
});

// Reported: wrong export, wrong module, dynamic require, or partial branch.
vi.mock("./icons", () => partialIcons());
vi.mock("./icons", () => otherModuleIcons());
vi.mock("./icons", () => require(dynamicModule).allIcons());
vi.mock("./icons", () => {
  if (flag) return allIcons();
  return { Extra: vi.fn() };
});
