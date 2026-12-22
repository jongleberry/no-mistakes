import { execFile } from "node:child_process";

const method = "GET";
const val = "v";

// -f and -F in all three spellings (separate, attached, attached with =) without -X
execFile("gh", ["api", "-f", "a=1", "repos/o/r/issues"]);
execFile("gh", ["api", "-fa=1", "repos/o/r/issues"]);
execFile("gh", ["api", "-f=a=1", "repos/o/r/issues"]);
execFile("gh", ["api", "repos/o/r/issues", "-f", "a=1"]);
execFile("gh", ["api", "repos/o/r/issues", "-fa=1"]);
execFile("gh", ["api", "repos/o/r/issues", "-f=a=1"]);
execFile("gh", ["api", "-F", "n=1", "repos/o/r/issues"]);
execFile("gh", ["api", "-Fn=1", "repos/o/r/issues"]);
execFile("gh", ["api", "-F=n=1", "repos/o/r/issues"]);
execFile("gh", ["api", "repos/o/r/issues", "-F", "n=1"]);
execFile("gh", ["api", "repos/o/r/issues", "-Fn=1"]);
execFile("gh", ["api", "repos/o/r/issues", "-F=n=1"]);
// -X= empty value with -F before and after endpoint
execFile("gh", ["api", "-X=", "-F", "page=2", "repos/o/r/issues"]);
execFile("gh", ["api", "repos/o/r/issues", "-F", "page=2", "-X="]);
// Clean: -X in all three spellings with -F before and after endpoint
execFile("gh", ["api", "-X", "GET", "-F", "page=2", "repos/o/r/issues"]);
execFile("gh", ["api", "-XGET", "-F", "page=2", "repos/o/r/issues"]);
execFile("gh", ["api", "-X=GET", "-F", "page=2", "repos/o/r/issues"]);
execFile("gh", ["api", "repos/o/r/issues", "-F", "page=2", "-X", "GET"]);
execFile("gh", ["api", "repos/o/r/issues", "-F", "page=2", "-XGET"]);
execFile("gh", ["api", "repos/o/r/issues", "-F", "page=2", "-X=GET"]);
// Dynamic -X= with -F (ESLint treats dynamic method as uncertain and skips silently)
execFile("gh", ["api", `-X=${method}`, "-F", "page=2", "repos/o/r/issues"]);
execFile("gh", ["api", "repos/o/r/issues", "-F", "page=2", `-X=${method}`]);
// Clean: -q, -t, -H in all three spellings before and after endpoint
execFile("gh", ["api", "-q", ".name", "repos/o/r/issues"]);
execFile("gh", ["api", "-q.name", "repos/o/r/issues"]);
execFile("gh", ["api", "-q=.name", "repos/o/r/issues"]);
execFile("gh", ["api", "repos/o/r/issues", "-q", ".name"]);
execFile("gh", ["api", "repos/o/r/issues", "-q.name"]);
execFile("gh", ["api", "repos/o/r/issues", "-q=.name"]);
execFile("gh", ["api", "-t", "{{.}}", "repos/o/r/issues"]);
execFile("gh", ["api", "-t{{.}}", "repos/o/r/issues"]);
execFile("gh", ["api", "-t={{.}}", "repos/o/r/issues"]);
execFile("gh", ["api", "repos/o/r/issues", "-t", "{{.}}"]);
execFile("gh", ["api", "repos/o/r/issues", "-t{{.}}"]);
execFile("gh", ["api", "repos/o/r/issues", "-t={{.}}"]);
execFile("gh", ["api", "-H", "X-Test: 1", "repos/o/r/issues"]);
execFile("gh", ["api", "-HX-Test: 1", "repos/o/r/issues"]);
execFile("gh", ["api", "-H=X-Test: 1", "repos/o/r/issues"]);
execFile("gh", ["api", "repos/o/r/issues", "-H", "X-Test: 1"]);
execFile("gh", ["api", "repos/o/r/issues", "-HX-Test: 1"]);
execFile("gh", ["api", "repos/o/r/issues", `-H=X-Test: ${val}`]);
