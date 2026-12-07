import { describe, expect, it } from "vitest";

interface User {
  id: string;
}
function load(): User {
  return { id: Math.random().toString() };
}
function loadName(): string {
  return Math.random().toString();
}

describe("probe", () => {
  it("type-based codes", () => {
    const user = load();
    expect(user).toBeDefined(); // expected defined-by-type
    expect(user).toBeTruthy(); // expected truthy-by-type
    const name = loadName();
    expect(name).not.toBeUndefined(); // expected defined-by-type
    expect(name.length).toBe(3);
  });
});
