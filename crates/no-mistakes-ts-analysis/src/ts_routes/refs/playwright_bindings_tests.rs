use super::*;

#[test]
fn extracts_playwright_request_calls_only_for_playwright_bindings() {
    let with_pw = r#"
import { test, request as pwRequest } from "@playwright/test";
import * as pw from "@playwright/test";
test("api", async ({ request, page, context }) => {
  await request.get("/api/items/1");
  await page.request.post("/api/items");
  await context.request.delete("/api/items/1");
  const api = await pwRequest.newContext();
  await api.put("/api/items/1");
  const nsApi = await pw.request.newContext();
  await nsApi.patch("/api/items/1");
  await pwRequest.get("/api/factory-not-context");
  await request.get("https://example.com/api/skip");
  await other.get("/api/skip");
});
test("aliased", async ({ request: client }) => {
  await client.head("/api/health");
});
test("shadowed", async ({ request }) => {
  const request = { get: (_u: string) => null };
  await request.get("/api/shadowed");
});
function plainParam(request: any) {
  return request.get("/api/plain-param");
}
"#;
    let refs: Vec<_> = extract_route_refs(with_pw, "e2e/api.spec.ts")
        .into_iter()
        .map(|r| (r.method, r.pattern))
        .collect();
    assert_eq!(
        refs,
        vec![
            (Some("GET".to_string()), "/api/items/1".to_string()),
            (Some("POST".to_string()), "/api/items".to_string()),
            (Some("DELETE".to_string()), "/api/items/1".to_string()),
            (Some("PUT".to_string()), "/api/items/1".to_string()),
            (Some("PATCH".to_string()), "/api/items/1".to_string()),
            (Some("HEAD".to_string()), "/api/health".to_string()),
        ]
    );

    let foreign_import = r#"
import { test } from "@playwright/test";
import { request } from "./client";
test("foreign", async () => {
  await request.get("/api/items/1");
});
"#;
    assert!(extract_route_refs(foreign_import, "e2e/foreign.spec.ts").is_empty());

    let without_pw = r#"
async function run(request: any) {
  await request.get("/api/items/1");
}
"#;
    assert!(extract_route_refs(without_pw, "src/helper.ts").is_empty());

    let origin_and_hooks = r#"
import { test } from "@playwright/test";
import pwDefault from "@playwright/test";
import type { APIRequestContext, Page, Playwright } from "@playwright/test";
import type * as pwTypes from "@playwright/test";

function load({ request }: { request: { get: (u: string) => Promise<unknown> } }) {
  return request.get("/api/unrelated-top");
}
test("nested unrelated", async ({ request }) => {
  function inner({ request }: { request: any }) {
    return request.get("/api/unrelated-nested");
  }
  await inner({ request });
  await request.get("/api/fixture-ok");
});
test.only("only modifier", async ({ request }) => {
  await request.get("/api/only-modifier");
});
pwDefault.test("ns test", async ({ request }) => {
  await request.get("/api/ns-test");
});
async function typed(
  { request }: { request: APIRequestContext },
  page: Page,
  client: pwTypes.APIRequestContext,
  nsPage: pwTypes.Page,
  pw: Playwright,
) {
  const fromPw = await pw.request.newContext();
  return Promise.all([
    request.get("/api/typed-destructured"),
    page.request.post("/api/typed-page"),
    client.delete("/api/typed-ns"),
    nsPage.request.get("/api/ns-page"),
    fromPw.get("/api/typed-pw"),
  ]);
}
let api: APIRequestContext;
test.beforeAll(async ({ playwright }) => {
  api = await playwright.request.newContext();
});
test("beforeAll client", async () => {
  await api.get("/api/before-all");
});
let api2: APIRequestContext;
test.beforeEach(async function ({ playwright }) {
  const _note = 1;
  api2 = await playwright.request.newContext();
});
test("beforeEach fn client", async () => {
  await api2.get("/api/before-each-fn");
});
test("inline playwright newContext", async ({ playwright }) => {
  const localApi = await playwright.request.newContext();
  await localApi.post("/api/pw-inline");
});
const myTest = test.extend<{ api: APIRequestContext; tuple: null; method: null }>({
  api: async ({ request }, use) => {
    await request.put("/api/extend-fixture");
    await use(request);
  },
  tuple: [
    async ({ request }, use) => {
      await request.get("/api/tuple");
      await use(null);
    },
    { scope: "worker" },
  ],
  async method({ request }, use) {
    await request.get("/api/method");
    await use(null);
  },
});
myTest("extended", async ({ request }) => {
  await request.patch("/api/extended-test");
});
test.describe("scoped beforeAll", () => {
  let scopedApi: APIRequestContext;
  test.beforeAll(async ({ playwright }) => {
    scopedApi = await playwright.request.newContext();
  });
  test("uses scoped", async () => {
    await scopedApi.head("/api/scoped-before-all");
  });
});
"#;
    let hook_refs: Vec<_> = extract_route_refs(origin_and_hooks, "e2e/origins.spec.ts")
        .into_iter()
        .map(|r| (r.method, r.pattern))
        .collect();
    assert_eq!(
        hook_refs,
        vec![
            (Some("GET".to_string()), "/api/fixture-ok".to_string()),
            (Some("GET".to_string()), "/api/only-modifier".to_string()),
            (Some("GET".to_string()), "/api/ns-test".to_string()),
            (
                Some("GET".to_string()),
                "/api/typed-destructured".to_string()
            ),
            (Some("POST".to_string()), "/api/typed-page".to_string()),
            (Some("DELETE".to_string()), "/api/typed-ns".to_string()),
            (Some("GET".to_string()), "/api/ns-page".to_string()),
            (Some("GET".to_string()), "/api/typed-pw".to_string()),
            (Some("GET".to_string()), "/api/before-all".to_string()),
            (Some("GET".to_string()), "/api/before-each-fn".to_string()),
            (Some("POST".to_string()), "/api/pw-inline".to_string()),
            (Some("PUT".to_string()), "/api/extend-fixture".to_string()),
            (Some("GET".to_string()), "/api/tuple".to_string()),
            (Some("GET".to_string()), "/api/method".to_string()),
            (Some("PATCH".to_string()), "/api/extended-test".to_string()),
            (
                Some("HEAD".to_string()),
                "/api/scoped-before-all".to_string()
            ),
        ]
    );
}
