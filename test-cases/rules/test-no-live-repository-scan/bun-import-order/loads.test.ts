import { mock, test } from "bun:test";
import "./static";
require("./early");
await import("./before");
mock.module("./static", () => ({}));
mock.module("./early", () => ({}));
mock.module("./before", () => ({}));
mock.module("./late", () => ({}));
mock.module("./after", () => ({}));
mock.module("./nested", () => ({}));
if (process.env.MOCK) mock.module("./maybe", () => ({}));
function load() { require("./late"); }
load();
await import("./after");
require("./maybe");
await import("./bridge");
test("ready", () => {});
