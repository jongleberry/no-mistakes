const path = require("path");
const { Root } = require("protobufjs");
test("hero", () => void new Root().loadSync(path.join(__dirname, "hero.proto")).lookupType("Hero"));
