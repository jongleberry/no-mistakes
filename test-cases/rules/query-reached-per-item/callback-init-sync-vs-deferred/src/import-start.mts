await import("./import-before-entry.mjs");
Promise.resolve = () => null;
await import("./import-after-entry.mjs");
