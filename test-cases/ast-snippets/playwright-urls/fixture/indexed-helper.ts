await router.visit("/ignored", "/second");
await other.visit("/first", "/ignored");
await router.visit(...args, "/shifted");
await router.visit("/missing");
await router.goto("/ignored", "/goto");
