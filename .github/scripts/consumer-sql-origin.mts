import { createRequire } from "node:module";
import { resolve } from "node:path";

// The workflow checks out only scripts alongside the installed pnpm consumer.
// Resolve both Babel packages from that install, failing closed if unavailable.
export function sqlOrigin(source: Buffer, span: [number, number]) {
  const require = createRequire(resolve("node_modules/.pnpm/node_modules/package.json"));
  const { parse } = require("@babel/parser");
  const traverse = require("@babel/traverse").default;
  const text = source.toString("utf8");
  const offset = (index: number) => Buffer.byteLength(text.slice(0, index));
  let line: number | undefined;
  traverse(parse(text, { sourceType: "module", plugins: ["typescript"] }), {
    CallExpression(call) {
      if (offset(call.node.start) !== span[0] || offset(call.node.end) !== span[1]) return;
      const argument = builderArgument(call.get("arguments")[0]);
      const init = builderTemplate(argument);
      if (!init?.isTaggedTemplateExpression()) return;
      const first = init.node.quasi.quasis[0];
      // Only a statement starting in the static head of the template is attributable.
      const head = first.value.raw;
      const start = /^\s*(?:\/\*[^*]*\*\/\s*)?(?=SELECT\b|WITH\b)/i.exec(head);
      if (start) line = first.loc.start.line + start[0].split("\n").length - 1;
    },
  });
  return line;
}

function builderArgument(argument) {
  if (argument?.isCallExpression()) {
    const callee = argument.get("callee");
    if (!callee.isIdentifier()) return;
    const helper = callee.scope.getBinding(callee.node.name);
    if (!helper?.constant || !helper.path.isFunctionDeclaration() ||
        helper.referencePaths.length !== 1 || helper.path.node.async || helper.path.node.generator) return;
    const last = helper.path.get("body.body").at(-1);
    if (!last?.isReturnStatement()) return;
    let returns = 0;
    helper.path.traverse({ ReturnStatement() { returns++; } });
    if (returns !== 1) return;
    return last.get("argument");
  }
  return argument;
}

function builderTemplate(argument) {
  if (!argument?.isIdentifier()) return;
  const binding = argument.scope.getBinding(argument.node.name);
  if (binding?.kind !== "const" || !binding.constant || !binding.path.isVariableDeclarator() ||
      !binding.path.get("id").isIdentifier() || binding.path.node.end >= argument.node.start) return;
  // Sharing a builder between executors would make the location ambiguous.
  for (const ref of binding.referencePaths) {
    if (ref.node === argument.node) continue;
    const member = ref.parentPath;
    if (!member.isMemberExpression({ computed: false }) || member.node.object !== ref.node ||
        !member.get("property").isIdentifier({ name: "append" }) ||
        !member.parentPath.isCallExpression() || member.parentPath.node.callee !== member.node) return;
  }
  return binding.path.get("init");
}
