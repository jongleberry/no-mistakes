"use strict";

const { rule } = require("../helpers");
const { ruleSuppression } = require("../rule-suppression");
const { names, tag, prop, spread, literal, parents, mentions } = require("./react-feedback");
const { unwrapExpression } = require("./async-ast");

const defaults = ["busy", "saving", "pending", "submitting", "loading"];
const buttons = new Set(["button", "submit", "image"]);
const nonText = new Set(["checkbox", "radio", "file", "range", "color"]);

function lockedBy(element, key) {
  const attr = prop(element, key);
  const value = unwrapExpression(attr?.value?.expression);
  return attr && !(value?.type === "Literal" && value.value === false);
}

function editable(element, name, type, fields) {
  if (!fields.has(name) || spread(element) || lockedBy(element, "disabled")) return false;
  if (name === "input" && (type === null || type === "hidden" || type === "reset")) return false;
  return (
    name === "select" || (name === "input" && nonText.has(type)) || !lockedBy(element, "readOnly")
  );
}

module.exports = rule(
  {
    type: "problem",
    docs: { description: "Lock editable fields while a form saves", recommended: false },
    schema: [
      {
        type: "object",
        additionalProperties: false,
        properties: {
          buttonComponents: names,
          fieldComponents: names,
          busyWords: names,
        },
      },
    ],
    messages: {
      unlocked:
        "Edits made while saving can be lost. Disable this field or a surrounding fieldset while the request runs.",
    },
  },
  (context) => {
    const {
      buttonComponents = [],
      fieldComponents = [],
      busyWords = defaults,
    } = context.options[0] ?? {};
    const words = new Set(busyWords.map((word) => word.toLowerCase()));
    const fields = new Set(["input", "textarea", "select", ...fieldComponents]);
    const suppressed = ruleSuppression(context, "react-form-locks-fields-while-saving");
    const forms = new Map();
    return {
      JSXElement(node) {
        const name = tag(node);
        if (name === "form") {
          if (prop(node, "onSubmit")) forms.set(node, { busy: false, fields: [] });
          return;
        }
        if (!forms.size) return;
        const value = literal(node, "type");
        const type = typeof value === "string" ? value.toLowerCase() : value;
        const configured = buttonComponents.includes(name);
        const button = configured || name === "button" || (name === "input" && buttons.has(type));
        if (!button && !editable(node, name, type, fields)) return;
        let form;
        for (const { element } of parents(node)) {
          if (!element) continue;
          const ancestor = tag(element);
          if (
            !button &&
            ancestor === "fieldset" &&
            (spread(element) || lockedBy(element, "disabled"))
          )
            return;
          if (ancestor === "form") {
            if (form || !forms.has(element)) return;
            form = forms.get(element);
          }
        }
        if (!form) return;
        if (!button) form.fields.push(node.openingElement);
        else if (
          (configured && prop(node, "loading")) ||
          mentions(prop(node, "disabled")?.value?.expression, words)
        )
          form.busy = true;
      },
      "JSXElement:exit"(node) {
        const form = forms.get(node);
        forms.delete(node);
        if (!form?.busy) return;
        for (const field of form.fields) {
          if (!suppressed(field)) context.report({ node: field, messageId: "unlocked" });
        }
      },
    };
  },
);
