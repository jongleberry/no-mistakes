const { install } = await import("./immediate-writer.mjs");
install();
await import("./immediate-entry.mjs");
