const path = require("node:path");
const { loadSync } = require("@grpc/proto-loader");
test("hero", () => expect(loadSync("hero.proto", { includeDirs: ["missing", path.join(__dirname, "protos"), "."] }).Hero).toBeDefined());
