/** Named runner projects in the tests field of integration-test-no-mocks
 * and test-no-unmocked-dynamic-imports rule entries. */
export interface MockRuleTestTargets {
  bun?: string[];
  vitest?: string[];
  playwright?: string[];
}
