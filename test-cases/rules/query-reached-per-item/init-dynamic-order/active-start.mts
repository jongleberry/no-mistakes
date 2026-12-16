const { install } = await import("./writer.mjs");
install();
await import("./active-entry.mjs");
