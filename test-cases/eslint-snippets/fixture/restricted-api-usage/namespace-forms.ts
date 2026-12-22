import * as runner from "@example/test-runner";
import cjsRunner = require("@example/test-runner");

declare const dynamicKey: string;
declare const flag: boolean;
declare const fallback: typeof runner;
declare const exportsHolder: { ns?: unknown };
declare function forward(value: unknown): void;

runner.test("direct member", () => {});
runner.mergeTests({}, {});
runner.default("default member", () => {});
(0, runner).test("sequence receiver", () => {});
cjsRunner.test("import-equals member", () => {});

const {
  test: destructuredTest,
  mergeTests: destructuredMerge,
  default: destructuredDefault,
} = runner;
void [destructuredTest, destructuredMerge, destructuredDefault];

runner[dynamicKey];
(0, runner)[dynamicKey];
const { [dynamicKey]: computedDestructure } = runner;
void computedDestructure;

export { runner };
export { runner as renamedRunner };
export default runner;
export import exportedCjsRunner = require("@example/test-runner");

forward(runner);
const boxed = { runner };
const spread = { ...runner };
const list = [runner];
const returned = () => runner;
exportsHolder.ns = runner;
let allowedOnly: unknown;
forward(({ expect: allowedOnly } = runner));
void [boxed, spread, list, returned, allowedOnly];
(flag ? runner : fallback).expect(1);
const wrappedAsAlias = runner as unknown;
const sequenceAlias = (0, runner);
let reassignedSequenceAlias: unknown;
reassignedSequenceAlias = (0, runner);
void [wrappedAsAlias, sequenceAlias, reassignedSequenceAlias];
