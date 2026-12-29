const path = require("path");
const { loadSync } = require("@grpc/proto-loader");
test("hero", () => expect(loadSync(path.join(__dirname, "hero.proto")).Hero).toBeDefined());
