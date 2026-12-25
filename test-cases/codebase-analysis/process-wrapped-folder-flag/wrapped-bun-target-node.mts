declare function bunExe(): string;

Bun.spawn([bunExe(), "server.mjs", "--target", "node"]);
