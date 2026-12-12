const direct = { baseURL: "https://unused.invalid", testIdAttribute: "data-unused" };
const browser = {
  ...direct,
  use: { baseURL: "https://mixed.invalid", testIdAttribute: "data-key" },
};
const reset = { baseURL: undefined, testIdAttribute: undefined };
export const projects = [
  { ...browser, name: "imported", testDir: "browser" },
  { ...direct, ...reset, name: "spread-reset" },
  { ...direct, use: reset, name: "nested-reset" },
  { ...direct, ...{ testDir: "extra" }, name: "preserved" },
];
