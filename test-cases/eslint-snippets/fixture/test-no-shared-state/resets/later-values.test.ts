import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { admin, createUser, team, users } from "./support";
import type { User } from "./support";

let user: User;
let member: User;
let viewer: User;
let started: User = admin;
let named: User = admin;
let renewed: User = createUser();

function signInAsAdmin() {
  viewer = admin;
}

function resetNamed() {
  named = createUser();
}

beforeEach(() => {
  user = createUser();
  member = createUser();
  viewer = createUser();
});

afterEach(() => {
  started = createUser();
  renewed = createUser();
});
afterEach(resetNamed);

it("takes a shared object itself", () => {
  user = admin;
  user.name = "Grace"; // report
  expect(user.name).toBe("Grace");
});

it("keeps what the hook made", () => {
  user.name = "Grace";
  expect(user.name).toBe("Grace");
});

it("takes a new object itself", () => {
  user = createUser();
  user.name = "Grace";
  expect(user.name).toBe("Grace");
});

it.each(users)("takes a shared row", (row) => {
  user = row;
  user.name = "Grace"; // report
  expect(user.name).toBe("Grace");
});

it("gets a shared object from a helper", () => {
  signInAsAdmin();
  viewer.name = "Grace"; // report
  expect(viewer.name).toBe("Grace");
});

it("runs before the first afterEach", () => {
  started.name = "Grace"; // report
  named.name = "Grace"; // report
  renewed.name = "Grace";
  expect(started.name).toBe("Grace");
});

describe("a suite that adds the shared team", () => {
  beforeEach(() => {
    member.team = team;
  });

  it("changes the shared team", () => {
    member.team.name = "Core"; // report
    expect(member.team.name).toBe("Core");
  });
});

describe("a suite without the shared team", () => {
  it("changes its own team, which a hook elsewhere uses", () => {
    member.team.name = "Core"; // report
    expect(member.team.name).toBe("Core");
  });
});
