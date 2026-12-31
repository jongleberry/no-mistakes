// Compare top-level collections as multisets. Preserve duplicate rows and nested order.
function rows(report) {
  const stringify = (value) =>
    JSON.stringify(value, (_, item) =>
      item && typeof item === "object" && !Array.isArray(item)
        ? Object.fromEntries(Object.entries(item).sort(([a], [b]) => a.localeCompare(b)))
        : item,
    );
  if (Array.isArray(report)) return report.map(stringify);
  return Object.entries(report).flatMap(([key, value]) =>
    Array.isArray(value)
      ? value.map((row) => key + ": " + stringify(row))
      : [key + "=" + stringify(value)],
  );
}

function difference(left, right) {
  const counts = new Map();
  for (const row of right) counts.set(row, (counts.get(row) ?? 0) + 1);
  return left.filter((row) => {
    if (!counts.get(row)) return true;
    counts.set(row, counts.get(row) - 1);
    return false;
  });
}

export function compare(base, head) {
  if (head.failure)
    return [base.failure === head.failure ? "known failure" : "problem", head.failure];
  if (base.failure) return ["changed", "published failed: " + base.failure];
  const before = rows(base.report);
  const after = rows(head.report);
  const added = difference(after, before);
  const removed = difference(before, after);
  if (!added.length && !removed.length && base.status === head.status) {
    const shape = (report) =>
      Array.isArray(report) ? "array" : JSON.stringify(Object.keys(report).sort());
    return shape(base.report) === shape(head.report)
      ? ["same", ""]
      : ["changed", "+0 −0 report fields changed"];
  }
  const samples = (list, sign) => list.slice(0, 2).map((row) => sign + row.slice(0, 140));
  return [
    "changed",
    [
      `+${added.length} −${removed.length}`,
      ...(base.status === head.status ? [] : [`exit ${base.status} → ${head.status}`]),
      ...samples(added, "+"),
      ...samples(removed, "−"),
    ].join(" "),
  ];
}

export function render(results) {
  const escape = (text) =>
    text
      .replaceAll("&", "&amp;")
      .replaceAll("<", "&lt;")
      .replaceAll(">", "&gt;")
      .replaceAll("|", "&#124;")
      .replaceAll("`", "&#96;")
      .replace(/\s+/g, " ");
  const order = [
    "problem",
    "unavailable",
    "known failure",
    "changed",
    "same",
    "completed",
    "not run",
  ];
  const lines = ["| Result | Project | Repeat | Detail |", "|---|---|---|---|"];
  for (const [state, reason, repo, command] of results.toSorted(
    (a, b) => order.indexOf(a[0]) - order.indexOf(b[0]),
  )) {
    const detail = escape(reason.slice(0, 750));
    if (state === "problem" || state === "unavailable") {
      console.log(`::warning::${repo} ${command} — ${detail.replaceAll("%", "%25")}`);
    }
    lines.push(
      `| ${state} | ${repo} | \`${command}\` | ${detail ? "<code>" + detail + "</code>" : ""} |`,
    );
  }
  return lines.join("\n") + "\n";
}

const repeat = (command) => `no-mistakes ${command} --root . --format json`;

export function skipped({ repo, commands }, reason) {
  return commands.map((command) => ["not run", reason, repo, repeat(command)]);
}

export function record(results, repo, command, base, head) {
  if (![base, head].some((result) => result.skipped || result.failure === "timeout")) {
    results.push([...compare(base, head), repo, repeat(command)]);
    return;
  }
  // A comparison would hide a shared timeout or imply that both versions ran.
  for (const [version, result] of [
    ["published", base],
    ["main", head],
  ]) {
    const state = result.skipped ? "not run" : result.failure ? "problem" : "completed";
    const detail = result.skipped ?? result.failure ?? "no comparison";
    results.push([state, version + ": " + detail, repo, repeat(command)]);
  }
}
