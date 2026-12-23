"use strict";

const NON_EMPTY_STRING = { type: "string", minLength: 1 };
const ELEMENT_PATTERN = "^[a-z][a-zA-Z0-9:-]*$";
const ELEMENT_RE = new RegExp(ELEMENT_PATTERN);
const LITERAL_VALUE = { type: ["string", "number", "boolean", "null"] };
const ALLOWED_ROOT_KEYS = new Set(["targets"]);
const ALLOWED_TARGET_KEYS = new Set([
  "element",
  "source",
  "sourcePattern",
  "imported",
  "attribute",
  "value",
  "requiredProp",
  "reportSpread",
  "message",
]);

const targetProperties = {
  element: { type: "string", minLength: 1, pattern: ELEMENT_PATTERN },
  source: NON_EMPTY_STRING,
  sourcePattern: NON_EMPTY_STRING,
  imported: NON_EMPTY_STRING,
  attribute: NON_EMPTY_STRING,
  value: LITERAL_VALUE,
  requiredProp: NON_EMPTY_STRING,
  reportSpread: { type: "boolean" },
  message: NON_EMPTY_STRING,
};

const schema = [
  {
    type: "object",
    additionalProperties: false,
    required: ["targets"],
    properties: {
      targets: {
        type: "array",
        minItems: 1,
        items: {
          type: "object",
          additionalProperties: false,
          required: ["message"],
          properties: targetProperties,
          allOf: [
            {
              oneOf: [
                {
                  required: ["element"],
                  not: {
                    anyOf: [
                      { required: ["source"] },
                      { required: ["sourcePattern"] },
                      { required: ["imported"] },
                    ],
                  },
                },
                {
                  required: ["source", "imported"],
                  not: { anyOf: [{ required: ["element"] }, { required: ["sourcePattern"] }] },
                },
                {
                  required: ["sourcePattern", "imported"],
                  not: { anyOf: [{ required: ["element"] }, { required: ["source"] }] },
                },
              ],
            },
            {
              oneOf: [
                {
                  not: {
                    anyOf: [
                      { required: ["attribute"] },
                      { required: ["value"] },
                      { required: ["requiredProp"] },
                      { required: ["reportSpread"] },
                    ],
                  },
                },
                {
                  required: ["attribute", "value"],
                  not: { anyOf: [{ required: ["requiredProp"] }, { required: ["reportSpread"] }] },
                },
                {
                  required: ["requiredProp"],
                  not: { anyOf: [{ required: ["attribute"] }, { required: ["value"] }] },
                },
              ],
            },
          ],
        },
      },
    },
  },
];

function isNonEmptyString(value) {
  return typeof value === "string" && value.length > 0;
}

function isLiteralValue(value) {
  return (
    value === null ||
    typeof value === "string" ||
    typeof value === "boolean" ||
    (typeof value === "number" && Number.isFinite(value))
  );
}

function assertAllowedKeys(entry, allowed, label) {
  for (const key of Object.keys(entry)) {
    if (!allowed.has(key)) throw new Error(`${label}: unknown option '${key}'`);
  }
}

function validateSelector(target, label) {
  const hasElement = Object.hasOwn(target, "element");
  const hasSource = Object.hasOwn(target, "source");
  const hasPattern = Object.hasOwn(target, "sourcePattern");
  const hasImported = Object.hasOwn(target, "imported");
  if (hasElement && (hasSource || hasPattern || hasImported)) {
    throw new Error(
      `${label}: set either 'element' or 'source'/'sourcePattern' with 'imported', not both`,
    );
  }
  if (!hasElement && !hasSource && !hasPattern && !hasImported) {
    throw new Error(
      `${label}: set either 'element', or 'imported' with 'source' or 'sourcePattern'`,
    );
  }
  if (hasElement) {
    if (!isNonEmptyString(target.element) || !ELEMENT_RE.test(target.element)) {
      throw new Error(
        `${label}: 'element' must be a lowercase intrinsic tag name; match components with 'source' and 'imported'`,
      );
    }
    return;
  }
  if (hasSource && hasPattern) {
    throw new Error(`${label}: set 'source' or 'sourcePattern', not both`);
  }
  const from = hasPattern ? "sourcePattern" : "source";
  if (!isNonEmptyString(target[from]) || !isNonEmptyString(target.imported)) {
    throw new Error(`${label}: '${from}' and 'imported' must both be non-empty strings`);
  }
}

function validateCondition(target, label) {
  const hasAttribute = Object.hasOwn(target, "attribute");
  const hasValue = Object.hasOwn(target, "value");
  const hasRequiredProp = Object.hasOwn(target, "requiredProp");
  const hasReportSpread = Object.hasOwn(target, "reportSpread");
  if (hasAttribute !== hasValue) {
    throw new Error(`${label}: 'attribute' and 'value' must be set together`);
  }
  if (hasAttribute && hasRequiredProp) {
    throw new Error(`${label}: cannot combine 'attribute'/'value' with 'requiredProp'`);
  }
  if (hasReportSpread && !hasRequiredProp) {
    throw new Error(`${label}: 'reportSpread' requires 'requiredProp'`);
  }
  if (hasAttribute) {
    if (!isNonEmptyString(target.attribute)) {
      throw new Error(`${label}: 'attribute' must be a non-empty string`);
    }
    if (!isLiteralValue(target.value)) {
      throw new Error(`${label}: 'value' must be a string, finite number, boolean, or null`);
    }
  }
  if (hasRequiredProp && !isNonEmptyString(target.requiredProp)) {
    throw new Error(`${label}: 'requiredProp' must be a non-empty string`);
  }
  if (hasReportSpread && typeof target.reportSpread !== "boolean") {
    throw new Error(`${label}: 'reportSpread' must be a boolean`);
  }
}

function validateOptions(rawOptions) {
  if (!Array.isArray(rawOptions) || rawOptions.length === 0) return [];
  if (rawOptions.length > 1) {
    throw new Error("restricted-jsx accepts at most one options object");
  }
  const options = rawOptions[0];
  if (!options || typeof options !== "object" || Array.isArray(options)) {
    throw new Error("restricted-jsx options must be an object");
  }
  assertAllowedKeys(options, ALLOWED_ROOT_KEYS, "restricted-jsx");
  if (!Array.isArray(options.targets) || options.targets.length === 0) {
    throw new Error("restricted-jsx: 'targets' must be a non-empty array");
  }
  for (let index = 0; index < options.targets.length; index += 1) {
    const target = options.targets[index];
    const label = `restricted-jsx targets[${index}]`;
    if (!target || typeof target !== "object" || Array.isArray(target)) {
      throw new Error(`${label}: must be an object`);
    }
    assertAllowedKeys(target, ALLOWED_TARGET_KEYS, label);
    if (!isNonEmptyString(target.message)) {
      throw new Error(`${label}: 'message' must be a non-empty string`);
    }
    validateSelector(target, label);
    validateCondition(target, label);
  }
  return options.targets;
}

module.exports = { schema, validateOptions };
