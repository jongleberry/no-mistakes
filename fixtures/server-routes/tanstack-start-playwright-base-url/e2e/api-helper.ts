import { test as base } from "@playwright/test";

export const apiTest = base.extend<{ callAll: () => Promise<void> }>({
  callAll: async ({ request, baseURL }, use) => {
    const id = "1";
    await request.get("api/items/1");
    await request.get("http://localhost:3000/v1/api/health");
    await request.get("//localhost:3000/v1/api/legacy");
    await request.get(`//localhost:3000/v1/api/proto-tpl/${id}`);
    await request.get(`${baseURL}/api/prefixed`);
    await request.get("https://other.example.com/v1/api/external");
    await use(async () => {});
  },
});
