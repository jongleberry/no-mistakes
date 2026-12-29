import { test as base } from "@playwright/test";

export function customTest(title, body) {
  base(title, body);
}
customTest.beforeEach = base.beforeEach;

export const arrowTest = (title, body) => base(title, body);
arrowTest.beforeEach = base.beforeEach;

export const expressionTest = function (title, body) {
  return base(title, body);
};
expressionTest.beforeEach = base.beforeEach;

export function helper(title, body) {
  body(title);
}

export const restTest = (...args) => customTest(...args);
restTest.beforeEach = customTest.beforeEach;

export function ordinary(title, body) {
  helper(title, body);
}
