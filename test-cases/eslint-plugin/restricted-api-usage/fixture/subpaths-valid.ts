import { restricted } from "pkg-other";
import { restricted as scoped } from "@scope/pkg";
import { restricted as nested } from "other/pkg";
import { allowed } from "pkg/resource";
import * as sdk from "pkg/resource";
export * from "pkg-other";
sdk.allowed();
require("pkg-other/resource");
