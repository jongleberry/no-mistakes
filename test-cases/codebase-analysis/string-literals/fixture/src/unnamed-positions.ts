declare const jest: { mock(name: string): void };

jest.mock("./mocked");
export const resolved = require.resolve("some-package");
export const nested = module.require("./through-module");
export const chosen = (flag: boolean) => import(flag ? "./first" : "./second");
export const joined = (name: string) => require("./locales/" + name);
export const interpolated = (name: string) => `skipped.${name ?? "fallback.name"}`;
export const tagged = css`color.red`;
export const rawOnly = css`\unicode`;
export const worker = new URL("./worker.js", import.meta.url);
export const member = (table: Record<string, string>) => table["lookup.key"];
export abstract class Base {
  abstract "base.name": string;
}
