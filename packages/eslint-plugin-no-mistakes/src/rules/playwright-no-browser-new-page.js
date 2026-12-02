"use strict";

const { options, rule } = require("../helpers");
const { ruleSuppression } = require("../rule-suppression");
const { withSourceOwner } = require("./async-source-owner");
const { createBrowserBindings } = require("./playwright-browser-bindings");
const { createBrowserHelperResolver } = require("./playwright-browser-helpers");
const { createBrowserInspector } = require("./playwright-browser-inspect");

const RULE_ID = "playwright-no-browser-new-page";
const EMPTY_MODULES = new Set();

const browserNewPageRule = rule(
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
    const sourceFacts = { sources: null };
    const helperResolver = createBrowserHelperResolver(
      context,
      sourceFacts,
      (param, helperContext, followInner) => {
        let best = { kind: "clean", hitCycle: false };
        let hitCycle = false;
        const record = (next) => {
          if (best.kind === "newPage") return;
          if (next.kind === "newPage" || best.kind === "clean") best = next;
        };
        const helperInspector = createBrowserInspector(
          helperContext,
          createBrowserBindings(helperContext, EMPTY_MODULES),
          browserFixtureName,
          () => record({ kind: "newPage", chain: [] }),
          (_node, reason, chain = []) => record({ kind: "unanalyzable", reason, chain }),
          {
            followCall: followInner,
            onCycle: () => {
              hitCycle = true;
            },
            onHelperNewPage: (_node, chain) => record({ kind: "newPage", chain }),
          },
        );
        helperInspector.inspectBrowserParam(param);
        return { ...best, hitCycle };
      },
    );
    const calls = [];
    const reported = new Set();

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

    function reportUntraced(call, fn) {
      let uncertain = false;
      const mark = () => {
        uncertain = true;
      };
      createBrowserInspector(context, bindings, browserFixtureName, mark, mark, {
        followCall: (innerCall, argIndex) => helperResolver.evaluate(innerCall, argIndex, context),
        onHelperNewPage: mark,
      })(fn);
      if (uncertain) reportUnanalyzable(call, "an untraceable test binding");
    }

    const inspectCallback = createBrowserInspector(
      context,
      bindings,
      browserFixtureName,
      reportNewPage,
      reportUnanalyzable,
      {
        followCall: (call, argIndex) => helperResolver.evaluate(call, argIndex, context),
        onHelperNewPage: reportHelperNewPage,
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
      },
    };
  },
);

module.exports = withSourceOwner(browserNewPageRule, ["CallExpression", "Program:exit"]);
