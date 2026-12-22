import { execFile, spawn } from "node:child_process";
import util, { promisify, promisify as toAsync } from "node:util";
import { execa, execaSync } from "execa";

const execFileAsync = promisify(execFile);
const aliasedPromisify = toAsync;
const spawnAsync = aliasedPromisify(spawn);
const utilExecAsync = util.promisify(execFile);
const runAlias = execFileAsync;

execFileAsync("gh", ["api", "repos/a/b/issues?page=2"]);
execFileAsync("gh", ["api", "repos/a/b/issues", "-F", "page=2"]);
spawnAsync("gh", ["api", "repos/a/b/issues?page=2"]);
utilExecAsync("gh", ["api", "repos/a/b/issues", "-f", "page=2"]);
runAlias("gh", ["api", "repos/a/b/issues", "--raw-field", "page=2"]);
execa("gh", ["api", "repos/a/b/issues?page=2"]);
execaSync("gh", ["api", "repos/a/b/issues", "--field", "page=2"]);

const badArgs = ["api", "repos/a/b/issues?page=2"];
execFileAsync("gh", badArgs);

const multiUseBad = ["api", "repos/a/b/issues", "-F", "page=2"];
execFileAsync("gh", multiUseBad);
spawnAsync("gh", multiUseBad);

const cleanArgs = ["api", "-X", "GET", "repos/a/b/issues", "-F", "page=2"];
execFileAsync("gh", cleanArgs);
execFileAsync("gh", ["api", "--input", "body.json", "-X", "POST", "repos/a/b/issues"]);
execFileAsync("gh", ["pr", "list", "--limit", "5"]);
execa("git", ["api", "repos/a/b/issues?page=2"]);

const mutatedArgs = ["api", "repos/a/b/issues?page=2"];
mutatedArgs.push("-X", "GET");
execFileAsync("gh", mutatedArgs);

const aliasedArgs = ["api", "repos/a/b/issues", "-F", "page=2"];
const aliasRef = aliasedArgs;
aliasRef.push("-X", "GET");
execFileAsync("gh", aliasedArgs);

function addMethod(list) {
  list.push("-X", "GET");
}
const helperArgs = ["api", "repos/a/b/issues", "-F", "page=2"];
addMethod(helperArgs);
execFileAsync("gh", helperArgs);

export const exportedArgs = ["api", "repos/a/b/issues", "-F", "page=2"];
execFileAsync("gh", exportedArgs);

const namedExportArgs = ["api", "repos/a/b/issues", "-F", "page=2"];
execFileAsync("gh", namedExportArgs);

function shadowed(execFileAsync) {
  execFileAsync("gh", ["api", "repos/a/b/issues?page=2"]);
}
export { namedExportArgs, shadowed };
