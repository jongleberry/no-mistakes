"use strict";

const { unwrapExpression } = require("./async-ast");
const {
  eagerOperands,
  shortCircuitOperator,
  unconditionalChainReceiver,
} = require("./playwright-navigation-operand-shapes");

const MAX_ACTION_STATES = 32;

function emptyFlow() {
  return { pending: new Set(), actions: new Set(), possibleActions: new Set() };
}

function copyFlow({ pending, actions, possibleActions }) {
  return {
    pending: new Set(pending),
    actions: new Set(actions),
    possibleActions: new Set(possibleActions),
  };
}

function applyEvents(flows, event, site, report, member) {
  const confirmation = { page: event.page };
  if (member && event.kind === "action") {
    member.actionStarts.set(event.page, new Set(flows.flatMap((flow) => [...flow.pending])));
    if (member.confirmAction?.(event.page, flows)) return flows;
  }
  for (const flow of flows) applyEvent(flow, event, site, report, member, confirmation);
  return flows;
}

function applyEvent(flow, event, site, report, member, confirmation) {
  const { kind, page } = event;
  const confirmsAction = kind === "urlWait" || event.confirmsAction;
  if (kind === "action") {
    flow.actions.add(page);
    flow.possibleActions.delete(page);
    return;
  }

  const direct = kind === "navigation";
  if (direct || (confirmsAction && flow.actions.has(page))) {
    for (const pending of flow.pending) report(pending);
    flow.pending.clear();
    flow.pending.add({ site, page, allowsUrlAssertion: direct });
    flow.actions.delete(page);
    flow.possibleActions.delete(page);
    return;
  }
  const earlier =
    member && confirmsAction && !flow.possibleActions.has(page) ? [...flow.pending] : [];
  if (kind !== "urlWait") {
    for (const pending of flow.pending) {
      if (pending.page === page && (kind !== "urlAssertion" || pending.allowsUrlAssertion)) {
        flow.pending.delete(pending);
      }
    }
  }
  if (kind === "opaque") {
    flow.actions.delete(page);
    flow.possibleActions.delete(page);
  }
  if (confirmsAction) {
    const possible = flow.possibleActions.delete(page);
    if (possible || member) {
      const concurrent = possible ? undefined : confirmation;
      if (concurrent) recordConfirmation(member, confirmation, earlier);
      flow.pending.add({ site, page, allowsUrlAssertion: false, concurrent });
    }
  }
}

function recordConfirmation(trace, confirmation, earlier) {
  let pending = trace.confirmations.get(confirmation);
  if (!pending) {
    pending = new Set();
    trace.confirmations.set(confirmation, pending);
  }
  for (const obligation of earlier) pending.add(obligation);
}

function summarizeFlows(flows) {
  const summary = copyFlow(flows[0]);
  for (const flow of flows.slice(1)) {
    for (const pending of flow.pending) summary.pending.add(pending);
    for (const page of summary.actions) {
      if (flow.actions.has(page)) continue;
      summary.actions.delete(page);
      summary.possibleActions.add(page);
    }
    for (const page of [...flow.actions, ...flow.possibleActions]) {
      if (!summary.actions.has(page)) summary.possibleActions.add(page);
    }
  }
  return summary;
}

function joinFlows(left, right) {
  if (left.length === 0 || right.length === 0) return left.length ? left : right;
  const joined = [];
  const overflow = [];
  for (const flow of [...left, ...right]) {
    if (flow.possibleActions.size) {
      overflow.push(flow);
      continue;
    }
    const actions = [...flow.actions];
    const match = joined.find(
      (candidate) =>
        candidate.actions.size === actions.length &&
        actions.every((page) => candidate.actions.has(page)),
    );
    if (match) {
      for (const pending of flow.pending) match.pending.add(pending);
    } else if (joined.length < MAX_ACTION_STATES) {
      joined.push(flow);
    } else {
      overflow.push(flow);
    }
  }
  if (overflow.length) joined.push(summarizeFlows(overflow));
  return joined;
}

function shortCircuitFlows(operator, left, current, evaluateRight) {
  const operand = unwrapExpression(left);
  if (operand?.type === "Literal") {
    const value = operand.value;
    const evaluatesRight =
      operator === "??" ? value === null : Boolean(value) === (operator === "&&");
    return evaluatesRight ? evaluateRight(current) : current;
  }
  return joinFlows(evaluateRight(current.map(copyFlow)), current);
}

function conditionalFlows(test, current, consequent, alternate) {
  const condition = unwrapExpression(test);
  return condition.type === "Literal"
    ? (condition.value ? consequent : alternate)(current)
    : joinFlows(consequent(current.map(copyFlow)), alternate(current));
}

function awaitedOperand(node, current, member, evaluate) {
  if (!node || current.length === 0) return current;
  if (node.type === "ChainExpression") {
    return awaitedOperand(unconditionalChainReceiver(node), current, member, evaluate);
  }
  node = unwrapExpression(node);
  if (node.optional) return current;
  const visit = (item, flows = current) => awaitedOperand(item, flows, member, evaluate);
  switch (node.type) {
    case "AwaitExpression":
      return evaluate(node, current, true, member);
    case "ConditionalExpression":
      return conditionalFlows(
        node.test,
        visit(node.test),
        (flows) => visit(node.consequent, flows),
        (flows) => visit(node.alternate, flows),
      );
    case "MemberExpression":
      current = visit(node.object);
      return node.computed ? visit(node.property, current) : current;
    case "ObjectExpression":
      for (const property of node.properties) {
        if (property.type === "SpreadElement") current = visit(property.argument, current);
        else {
          if (property.computed) current = visit(property.key, current);
          current = visit(property.value, current);
        }
      }
      return current;
    case "SpreadElement":
      return visit(node.argument);
    case "CallExpression":
    case "NewExpression":
      return awaitedCallOperands(node, current, member, evaluate);
    default: {
      const operator = shortCircuitOperator(node);
      if (operator) {
        return shortCircuitFlows(operator, node.left, visit(node.left), (flows) =>
          visit(node.right, flows),
        );
      }
      for (const item of eagerOperands(node) ?? []) current = visit(item, current);
      return current;
    }
  }
}

function awaitedCallOperands(node, current, member, evaluate) {
  current = awaitedOperand(node.callee, current, member, evaluate);
  for (const argument of node.arguments) {
    current = awaitedOperand(argument, current, member, evaluate);
  }
  return current;
}

module.exports = {
  applyEvents,
  awaitedCallOperands,
  awaitedOperand,
  conditionalFlows,
  copyFlow,
  emptyFlow,
  joinFlows,
  recordConfirmation,
  shortCircuitFlows,
  summarizeFlows,
};
