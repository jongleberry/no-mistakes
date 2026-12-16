const { install } = await import("./skipped-writer.mjs");
install(false);
await import("./skipped-entry.mjs");
