"use strict";

const { options, rule } = require("../helpers");
const { ruleSuppression } = require("../rule-suppression");
const { createBrowserBindings } = require("./playwright-browser-bindings");
const { createBrowserHelperResolver } = require("./playwright-browser-helpers");
const { createBrowserInspector } = require("./playwright-browser-inspect");

const RULE_ID = "playwright-no-browser-new-page";

function helperBodySafe(fn, context) {
  const stack = [context.sourceCode.getScope(fn)];
  while (stack.length) {
    const scope = stack.pop();
    for (const { identifier: id } of scope.references) {
      if (
        id.name === "arguments" ||
        (id.name === "eval" && id.parent.type === "CallExpression" && id.parent.callee === id)
      ) {
        return false;
      }
    }
    stack.push(...scope.childScopes);
  }
  return true;
}

module.exports = rule(
  {
    type: "problem",
    docs: {
      description: "disallow browser.newPage() in favor of a configured shared page fixture",
      recommended: false,
    },
    schema: [
      {
        type: "object",
        properties: {
          fixtureName: { type: "string", pattern: "\\S" },
          browserFixtureName: { type: "string", pattern: "\\S" },
          registrationPackages: {
            type: "array",
            items: { type: "string", pattern: "\\S" },
            uniqueItems: true,
          },
          unanalyzable: { enum: ["finding", "ignore"] },
          message: { type: "string", pattern: "\\S" },
        },
        additionalProperties: false,
      },
    ],
    messages: {
      noBrowserNewPage: "{{message}}",
      helperBrowserNewPage:
        "Helper `{{helperName}}` calls {{browserFixtureName}}.newPage(). {{message}}",
      unanalyzable:
        "Cannot prove {{reason}} avoids {{browserFixtureName}}.newPage(). Use the shared `{{fixtureName}}` fixture directly, or make the browser usage statically visible.",
    },
  },
  (context) => {
    const option = options(context);
    const fixtureName = option.fixtureName ?? "page";
    const browserFixtureName = option.browserFixtureName ?? "browser";
    const reportUnanalyzableEnabled = (option.unanalyzable ?? "finding") === "finding";
    const defaultMessage = `Use the shared \`${fixtureName}\` fixture instead of ${browserFixtureName}.newPage(). Calling ${browserFixtureName}.newPage() creates an unmanaged context and page that bypass shared fixture setup and cleanup.`;
    const message = option.message ?? defaultMessage;
    const suppressed = ruleSuppression(context, RULE_ID);
    const bindings = createBrowserBindings(
      context,
      new Set(["@playwright/test", ...(option.registrationPackages ?? [])]),
    );
    const helperResolver = createBrowserHelperResolver(
      context,
      bindings,
      (fn, slot, followInner) => {
        if (!helperBodySafe(fn, context)) {
          return {
            kind: "unanalyzable",
            reason: "dynamic `arguments` or `eval`",
            chain: [],
            bounded: false,
          };
        }
        if (!fn.params[slot]) return { kind: "clean", bounded: false };
        let best = { kind: "clean", bounded: false };
        let bounded = false;
        const record = (next) => {
          if (best.kind === "newPage") return;
          if (next.kind === "newPage" || best.kind === "clean") best = next;
        };
        const helperInspector = createBrowserInspector(
          context,
          bindings,
          browserFixtureName,
          () => record({ kind: "newPage", chain: [] }),
          (_node, reason, chain = []) => record({ kind: "unanalyzable", reason, chain }),
          {
            followCall: followInner,
            onBounded: () => {
              bounded = true;
            },
            onHelperNewPage: (_node, chain) => record({ kind: "newPage", chain }),
          },
        );
        helperInspector.inspectBrowserParam(fn.params[slot]);
        return { ...best, bounded };
      },
    );
    const calls = [];
    const reported = new Set();
    const pendingHelperCalls = new Map();

    function reportNewPage(node) {
      if (reported.has(node) || suppressed(node)) return;
      reported.add(node);
      context.report({ node, messageId: "noBrowserNewPage", data: { message } });
    }

    function reportHelperNewPage(node, chain) {
      if (reported.has(node) || suppressed(node)) return;
      reported.add(node);
      context.report({
        node,
        messageId: "helperBrowserNewPage",
        data: { helperName: chain.join(" -> "), browserFixtureName, message },
      });
    }

    function reportUnanalyzable(node, reason, chain) {
      if (!reportUnanalyzableEnabled || reported.has(node) || suppressed(node)) return;
      reported.add(node);
      const formattedReason = chain?.length
        ? `helper \`${chain.join(" -> ")}\` (${reason})`
        : reason;
      context.report({
        node,
        messageId: "unanalyzable",
        data: { reason: formattedReason, browserFixtureName, fixtureName },
      });
    }

    function queueHelperFinding(node, next) {
      const existing = pendingHelperCalls.get(node);
      if (existing?.kind === "newPage") return;
      if (next.kind === "newPage" || !existing) pendingHelperCalls.set(node, next);
    }

    function reportUntraced(call, fn) {
      let uncertain = false;
      const mark = () => {
        uncertain = true;
      };
      createBrowserInspector(context, bindings, browserFixtureName, mark, mark, {
        followCall: (innerCall, argIndex) => helperResolver.evaluate(innerCall, argIndex),
        onHelperNewPage: mark,
      })(fn);
      if (uncertain) reportUnanalyzable(call, "an untraceable test binding");
    }

    const inspectCallback = createBrowserInspector(
      context,
      bindings,
      browserFixtureName,
      reportNewPage,
      (node, reason, chain) => {
        if (chain?.length) queueHelperFinding(node, { kind: "unanalyzable", reason, chain });
        else reportUnanalyzable(node, reason);
      },
      {
        followCall: (call, argIndex) => helperResolver.evaluate(call, argIndex),
        onHelperNewPage: (node, chain) => queueHelperFinding(node, { kind: "newPage", chain }),
      },
    );

    return {
      CallExpression(node) {
        calls.push(node);
      },
      "Program:exit"() {
        for (const call of calls) {
          const target = bindings.extractCallTarget(call);
          if (!target) continue;
          if (target.kind === "fn") inspectCallback(target.fn);
          else if (target.kind === "untraced") reportUntraced(call, target.fn);
          else reportUnanalyzable(target.node, target.reason);
        }
        for (const [node, finding] of pendingHelperCalls) {
          if (finding.kind === "newPage") reportHelperNewPage(node, finding.chain);
          else reportUnanalyzable(node, finding.reason, finding.chain);
        }
      },
    };
  },
);
