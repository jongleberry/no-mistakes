const { install } = await import("./delayed-writer.mjs");
install();
await import("./delayed-entry.mjs");
