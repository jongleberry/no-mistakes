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
