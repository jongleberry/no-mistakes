"use strict";

const { recordConfirmation } = require("./playwright-navigation-flow");

function eligibleSibling(member, candidate) {
  if (member.isAwaited) return !candidate.isAwaited && candidate.index < member.index;
  if (candidate.isAwaited) return candidate.index > member.index;
  return candidate !== member;
}

function matchConfirmations(entries) {
  const actionsByPage = new Map();
  for (const entry of entries) {
    for (const page of entry.actions) {
      const candidates = actionsByPage.get(page) ?? [];
      candidates.push(entry);
      actionsByPage.set(page, candidates);
    }
  }
  const matched = new Map();
  const awaited = entries.filter((entry) => entry.isAwaited);
  const concurrent = entries.filter((entry) => !entry.isAwaited);
  for (const member of [...awaited, ...concurrent]) {
    for (const confirmation of member.trace.confirmations.keys()) {
      const { page } = confirmation;
      const candidates = actionsByPage
        .get(page)
        ?.filter(
          (candidate) => !candidate.consumed.has(page) && eligibleSibling(member, candidate),
        );
      const action =
        candidates?.find((candidate) => candidate.after.actions.has(page)) ?? candidates?.[0];
      if (!action) continue;
      matched.set(confirmation, action);
      action.consumed.add(page);
    }
  }
  return matched;
}

function settleTraces(entries, matched, confirmPending, report, parent, complete) {
  for (const { trace } of entries) {
    for (const pending of trace.expired) {
      const obligation = confirmPending(pending);
      if (obligation) report(obligation);
    }
    for (const [confirmation, earlier] of trace.confirmations) {
      const { page } = confirmation;
      const action = matched.get(confirmation);
      if (!action) {
        if (parent) recordConfirmation(parent, confirmation, earlier);
        continue;
      }
      if (!action.after.actions.has(page)) continue;
      const outstanding = action.trace.actionStarts.get(page) ?? action.baseline.pending;
      for (const pending of earlier) {
        if (action.isAwaited && !outstanding.has(pending)) continue;
        const obligation = confirmPending(pending);
        if (obligation) report(obligation);
        complete?.pending.delete(pending);
      }
    }
  }
}

module.exports = { matchConfirmations, settleTraces };
