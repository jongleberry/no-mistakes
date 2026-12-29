const MAX_MD_ITEMS = 40;

function asArray(value) {
  return Array.isArray(value) ? value : [];
}

function buildImpactedChecksSummary(impacted) {
  const checks = asArray(impacted.data?.checks);
  const warnings = asArray(impacted.data?.warnings);
  return {
    ok: impacted.ok,
    exitCode: impacted.exitCode,
    signal: impacted.signal,
    error: impacted.error,
    checksCount: checks.length,
    checks: checks.map((c) => ({
      name: c.name,
      kind: c.kind,
      command: c.command,
      cwd: c.cwd,
      filesCount: c.files?.length ?? 0,
    })),
    fallbackTriggered: Boolean(impacted.data?.fallback_triggered),
    warningsCount: warnings.length,
    warnings,
    emptyResult: impacted.data?.empty_result ?? null,
    timingsMs: impacted.timingsMs,
    wallMs: impacted.wallMs,
    stderr: impacted.stderr,
  };
}

function buildVitestPlanSummary(vitest, vitestInventory) {
  const selectedTests = asArray(vitest.data?.selected_tests);
  if (
    vitest.data?.fallback_triggered &&
    !selectedTests.length &&
    vitest.data.fallback_reason?.startsWith("Run the full suite. Selected ")
  ) {
    throw new Error(`${vitest.data.fallback_reason} Regenerate with --full-suite-threshold off.`);
  }
  const selectedFiles = selectedTests.map((entry) => entry.test_file);
  const warnings = asArray(vitest.data?.warnings);
  const incomplete = asArray(vitest.data?.incomplete);
  const inventoryAvailable = vitestInventory.status === "ok" && vitestInventory.files.length > 0;
  const totalVitestFilesCount = inventoryAvailable ? vitestInventory.files.length : null;
  const selectedFraction = inventoryAvailable
    ? Number((selectedFiles.length / totalVitestFilesCount).toFixed(4))
    : null;
  return {
    ok: vitest.ok,
    exitCode: vitest.exitCode,
    signal: vitest.signal,
    error: vitest.error,
    selectedFilesCount: selectedFiles.length,
    totalVitestFilesCount,
    selectedFraction,
    vitestInventoryStatus: inventoryAvailable ? "ok" : "could-not-analyse",
    vitestInventoryUnavailableReason: inventoryAvailable
      ? null
      : vitestInventory.reason || "vitest inventory unavailable",
    vitestConfigMissing: Boolean(vitestInventory.configMissing),
    vitestUnrecognizedInclude: Boolean(vitestInventory.unrecognizedInclude),
    selectedFiles,
    executionTargetsCount: asArray(vitest.data?.execution_targets).length,
    fallbackTriggered: Boolean(vitest.data?.fallback_triggered),
    fallbackReason: vitest.data?.fallback_reason ?? null,
    incompleteCount: incomplete.length,
    incomplete,
    warningsCount: warnings.length,
    warnings,
    timingsMs: vitest.timingsMs,
    wallMs: vitest.wallMs,
    stderr: vitest.stderr,
  };
}

function buildSummary({ baseSha, headSha, cliBin, impacted, vitest, vitestInventory }) {
  const changedFiles = vitest.data?.changed_files ?? impacted.data?.changed_files ?? [];
  return {
    schemaVersion: 1,
    baseSha,
    headSha,
    cliBin,
    changedFilesCount: changedFiles.length,
    changedFiles,
    impactedChecks: buildImpactedChecksSummary(impacted),
    vitestPlan: buildVitestPlanSummary(vitest, vitestInventory),
  };
}

function fmtMs(value) {
  return typeof value === "number" ? `${value.toFixed(2)} ms` : "-";
}

function appendCappedList(lines, heading, emptyLine, items, formatRow) {
  lines.push("", heading, "");
  if (items.length === 0) lines.push(emptyLine);
  for (const item of items.slice(0, MAX_MD_ITEMS)) lines.push(formatRow(item));
  if (items.length > MAX_MD_ITEMS) lines.push(`- ... and ${items.length - MAX_MD_ITEMS} more`);
}

function appendPlannerErrorsSection(lines, ic, vp) {
  const errors = [
    ["impacted-checks", ic],
    ["tests plan vitest", vp],
  ].filter(([, item]) => !item.ok);
  if (errors.length === 0) return;
  lines.push("", "### Planner errors", "");
  for (const [label, item] of errors) {
    lines.push(`- \`${label}\`: ${item.error}`);
    if (item.stderr.trim()) lines.push(`  - stderr: \`${item.stderr.trim().slice(0, 400)}\``);
  }
}

function formatSelectedVitestRow(row) {
  const vias =
    [...new Set((row.reasons || []).flatMap((r) => r.via || []))].join(", ") || "unknown";
  return `- \`${row.test_file}\` (${row.confidence}, via: \`${vias}\`)`;
}

function formatVitestSelectionBullet(vp) {
  if (vp.vitestInventoryStatus === "could-not-analyse" || vp.totalVitestFilesCount === null) {
    const reason = vp.vitestInventoryUnavailableReason || "unknown reason";
    return `- **Vitest selection:** \`${vp.selectedFilesCount}\` selected (could-not-analyse — Vitest inventory unavailable: ${reason})`;
  }
  const pct = vp.selectedFraction === null ? "n/a" : `${(vp.selectedFraction * 100).toFixed(1)}%`;
  return `- **Vitest selection:** \`${vp.selectedFilesCount} / ${vp.totalVitestFilesCount}\` files (${pct})`;
}

function formatVitestSectionHeading(vp) {
  if (vp.vitestInventoryStatus === "could-not-analyse" || vp.totalVitestFilesCount === null) {
    return `### Selected Vitest files (${vp.selectedFilesCount}; could-not-analyse — Vitest inventory unavailable)`;
  }
  return `### Selected Vitest files (${vp.selectedFilesCount} / ${vp.totalVitestFilesCount})`;
}

function renderMarkdown(summary, vitestData) {
  const { impactedChecks: ic, vitestPlan: vp } = summary;
  const lines = [
    "## Shadow test planning",
    "",
    `- **Range:** \`${summary.baseSha}...${summary.headSha}\``,
    `- **Changed files:** \`${summary.changedFilesCount}\``,
    formatVitestSelectionBullet(vp),
    `- **Impacted checks selected:** \`${ic.checksCount}\``,
    `- **Fallback triggered:** \`impacted-checks=${ic.fallbackTriggered}\`, \`tests plan vitest=${vp.fallbackTriggered}\`${vp.fallbackReason ? ` (${vp.fallbackReason})` : ""}`,
    `- **Incomplete markers:** \`${vp.incompleteCount}\``,
    `- **Warnings:** \`impacted-checks=${ic.warningsCount}\`, \`tests plan vitest=${vp.warningsCount}\``,
    "",
    "### Timings",
    "",
    "| Command | Status | Wall | Reported `total` | `prepare` | `graph` | `select.vitest` |",
    "| --- | --- | ---: | ---: | ---: | ---: | ---: |",
    `| \`impacted-checks\` | ${ic.ok ? "ok" : `error (${ic.exitCode})`} | ${ic.wallMs} ms | ${fmtMs(ic.timingsMs.total)} | ${fmtMs(ic.timingsMs.prepare)} | ${fmtMs(ic.timingsMs.graph)} | ${fmtMs(ic.timingsMs["select.vitest"])} |`,
    `| \`tests plan vitest\` | ${vp.ok ? "ok" : `error (${vp.exitCode})`} | ${vp.wallMs} ms | ${fmtMs(vp.timingsMs.total)} | - | - | - |`,
  ];
  appendPlannerErrorsSection(lines, ic, vp);
  appendCappedList(
    lines,
    "### Impacted checks",
    "- (none)",
    ic.checks,
    (c) =>
      `- \`${c.name}\` (\`${c.kind}\`, ${c.filesCount} file(s)${c.cwd ? `, cwd: \`${c.cwd}\`` : ""}): \`${c.command.join(" ")}\``,
  );
  appendCappedList(
    lines,
    formatVitestSectionHeading(vp),
    "- (none)",
    asArray(vitestData?.selected_tests),
    formatSelectedVitestRow,
  );
  if (vp.incompleteCount > 0) {
    lines.push("", "### Incomplete", "");
    for (const item of vp.incomplete) {
      lines.push(`- \`${item.kind}\`: ${(item.files || []).join(", ")}`);
    }
  }
  const allWarnings = [
    ...ic.warnings.map((w) => ["impacted-checks", w]),
    ...vp.warnings.map((w) => ["tests plan vitest", w]),
  ];
  if (allWarnings.length > 0) {
    appendCappedList(
      lines,
      "### Warnings",
      "- (none)",
      allWarnings,
      ([src, w]) => `- \`${src}\` [\`${w.type}\`]: ${w.message}`,
    );
  }
  return `${lines.join("\n")}\n`;
}

export { buildSummary, renderMarkdown };
