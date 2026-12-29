// Report-only pull request release-note check. Reads the event payload as data
// and warns without failing when a pull request description has a missing or
// invalid "## Release note" section.
import { appendFileSync, readFileSync } from "node:fs";
import { parseNote } from "./release-notes.mts";

const DOCS_URL = "https://github.com/jongleberry/no-mistakes/blob/main/CONTRIBUTING.md#release-notes";
const USAGE = "usage: release-note-report.mts [event-json-path]";
const FIX_HINT =
  'Edit the pull request description to fix the "## Release note" section (use "None." if users will not notice the change); see CONTRIBUTING.md#release-notes.';

function escapeWorkflowCommandData(value: string): string {
  return value.replaceAll("%", "%25").replaceAll("\r", "%0D").replaceAll("\n", "%0A");
}

function codeFence(text: string): string {
  let longest = 2;
  for (const match of text.matchAll(/`+/g)) {
    if (match[0].length > longest) longest = match[0].length;
  }
  return "`".repeat(longest + 1);
}

function formatWarningSummary(label: string, message: string): string {
  const fence = codeFence(message);
  return [
    `### Release note warning (${label})`,
    "",
    `${fence}text`,
    message,
    fence,
    "",
    `Edit the pull request description to fix the \`## Release note\` section, or write \`None.\` if users will not notice the change. See [CONTRIBUTING.md#release-notes](${DOCS_URL}).`,
    "",
  ].join("\n");
}

function reportPullRequest(event: Record<string, any>) {
  const pr = event?.pull_request;
  if (!pr || typeof pr !== "object") {
    throw new Error("event payload has no pull_request object");
  }
  const number = typeof pr.number === "number" ? pr.number : 0;
  const label = number > 0 ? `PR #${number}` : "PR";
  const body = typeof pr.body === "string" ? pr.body : "";
  const bot = pr.user?.type === "Bot";
  try {
    const notes = parseNote({ body, bot }, number, null);
    if (notes === null) {
      const message = `${label}: bot pull request without a "## Release note" section (counted as None)`;
      return { ok: true, out: `${message}\n`, summary: `${message}.\n` };
    }
    if (notes.length === 0) {
      const message = `${label}: release note is valid (None)`;
      return { ok: true, out: `${message}\n`, summary: `${label}: release note is valid (\`None.\`).\n` };
    }
    const count = notes.length === 1 ? "1 entry" : `${notes.length} entries`;
    const message = `${label}: release note is valid (${count})`;
    return { ok: true, out: `${message}\n`, summary: `${message}.\n` };
  } catch (error) {
    const message = error.message;
    const annotation = escapeWorkflowCommandData(`${label}: ${message}. ${FIX_HINT}`);
    return {
      ok: false,
      out: `::warning title=Release note::${annotation}\n`,
      summary: formatWarningSummary(label, message),
    };
  }
}

function runReport(eventPath: string | undefined, options: { summaryPath?: string } = {}) {
  if (!eventPath) throw new Error(USAGE);
  const event = JSON.parse(readFileSync(eventPath, "utf8"));
  const result = reportPullRequest(event);
  if (options.summaryPath) appendFileSync(options.summaryPath, result.summary);
  return result;
}

if (import.meta.main) {
  try {
    const eventPath = process.argv[2] || process.env.GITHUB_EVENT_PATH;
    const { out } = runReport(eventPath, { summaryPath: process.env.GITHUB_STEP_SUMMARY });
    process.stdout.write(out);
  } catch (error) {
    console.error(error.message);
    process.exitCode = 1;
  }
}

export { codeFence, escapeWorkflowCommandData, reportPullRequest, runReport };
