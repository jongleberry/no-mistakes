const baseURL = "https://app.example";
const healthUrl = new URL("/health", baseURL);
void healthUrl;

let compat: string | false = false;
compat = "https://preview.invalid";

export const projects = [
  {
    name: "imported-read-only-primitive",
    testDir: "e2e",
    baseURL,
  },
  {
    name: "imported-reassigned-primitive",
    testDir: "e2e",
    baseURL: compat,
  },
];
