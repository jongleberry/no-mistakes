import { execFile } from "node:child_process";

const args = ["api", "repos/o/r/issues?q=x"] as const;
launch(["api", "repos/o/r/issues", "-F", "page=1"]);
launch(["api", "repos/o/r/issues", "-X", "GET", "-F", "page=1"]);
launch(["api", "graphql", "-f", "query=x"]);
launch(["other", "repos/o/r/issues?q=x"]);
launch([command, "repos/o/r/issues?q=x"]);
launch(["api", ...rest, "repos/o/r/issues?q=x"]);
// no-mistakes-disable-next-line gh-api-argument-safety -- reviewed request
launch(["api", "repos/o/r/issues?q=x", "-f", "x=y"]);

const known = ["api", "repos/o/r/issues?q=x", "-f", "x=y"];
execFile("gh", known);
gh(["api", "repos/o/r/issues?q=x", "-f", "x=y"]);
launch(args);

const appended = ["api", "repos/o/r/issues", "-F", "page=1"];
appended.push("-X", "GET");
execFile("gh", appended);
const base = ["api", "repos/o/r/issues", "-F", "page=1"];
launch([...base, "-X", "GET"]);
launch([...["api", "repos/o/r/issues", "-F", "page=1"], "-X", "GET"]);
launch(["api", "repos/o/r/issues", "-F", "page=1"].concat("-X", "GET"));
const indexed = ["api", "repos/o/r/issues", "-F", "page=1"];
indexed[4] = "-XGET";
launch(indexed);
const reusable = ["api", "repos/o/r/issues", "-F", "page=1"];
launch(reusable);
const [subcommand] = ["api", "repos/o/r/issues", "-F", "page=1"];
launch(subcommand);

function buildBase() {
  return ["api", "repos/o/r/issues", "-F", "page=1"];
}
execFile("gh", [...buildBase(), "-X", "GET"]);

export const exportedBase = ["api", "repos/o/r/issues", "-F", "page=1"];
const namedBase = ["api", "repos/o/r/issues", "-F", "page=1"];
export { namedBase };
