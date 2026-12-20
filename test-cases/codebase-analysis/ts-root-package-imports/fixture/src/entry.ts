import { helper } from "#utils/helper";
import { ext } from "#ext";
import { missing } from "#missing";
import { main } from "single-pkg";
import { sub } from "single-pkg/sub";
import { nope } from "single-pkg/missing";

export const result = [helper, ext, missing, main, sub, nope];
