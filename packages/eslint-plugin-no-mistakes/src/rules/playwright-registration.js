"use strict";

const registrationPackages = {
  type: "array",
  items: { type: "string", minLength: 1 },
  uniqueItems: true,
};

function registrationSchema(properties = {}) {
  return [
    {
      type: "object",
      additionalProperties: false,
      properties: { registrationPackages, ...properties },
    },
  ];
}

function registrationModules(context) {
  return new Set(context.options[0]?.registrationPackages ?? ["@playwright/test"]);
}

module.exports = { registrationModules, registrationSchema };
