import "pkg-other";
import * as sibling from "pkg-other";
import { restricted } from "pkgx";
import sub from "pkg/resource";
import "./pkg";
import alias = Space.Member;
export * from "pkg-other";
const local = 1;
export { local };
export import member = Space.Member;
type Lazy = import("pkg").Thing;
// no-mistakes-disable-next-line restricted-api-usage
import "pkg";
