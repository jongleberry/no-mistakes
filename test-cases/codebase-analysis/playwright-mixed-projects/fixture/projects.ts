const browser = { use: { baseURL: "https://mixed.invalid", testIdAttribute: "data-key" } };
export const projects = [{ ...browser, name: "imported", testDir: "browser" }];
