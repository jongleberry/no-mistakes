import * as api from "pkg";
import type { Type } from "pkg";
vi.mock(import("pkg"), () => ({}));
require("pkg");
import("pkg/sub");
import(name);
export * from "pkg";
