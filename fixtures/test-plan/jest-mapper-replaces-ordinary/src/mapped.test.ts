import { kind } from "@shared/util";
import { helperKind } from "./mapped-helper";
test("mapped", () => expect([kind, helperKind]).toEqual(["mock", "mock"]));
