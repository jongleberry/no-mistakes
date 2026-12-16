const { install } = await import("./generator-writer.mjs");
install();
await import("./generator-entry.mjs");
