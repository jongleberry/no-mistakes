import { jest } from "@jest/globals";
import { vi } from "vitest";
import { unconfiguredIcons } from "./icon-helpers";

declare const flag: boolean;
declare function missingIcons(): Record<string, unknown>;

async function allIcons() {
  return {
    ...(await vi.importActual("./icons")),
    Home: vi.fn(),
  };
}

const buildIcons = async () => ({
  ...(await vi.importActual("./icons")),
  Home: vi.fn(),
});

const makeIcons = async function () {
  const actual = await vi.importActual("./icons");
  return { ...actual, Home: vi.fn() };
};

async function passthroughIcons() {
  return vi.importActual("./icons");
}

async function returnConstIcons() {
  const actual = await vi.importActual("./icons");
  return actual;
}

async function forwardedIcons(getOriginal: () => Promise<Record<string, unknown>>) {
  return {
    ...(await getOriginal()),
    Home: vi.fn(),
  };
}

function syncJestIcons() {
  return {
    ...jest.requireActual("./icons-jest"),
    Home: jest.fn(),
  };
}

async function chainedOuter() {
  return allIcons();
}

function partialIcons() {
  return { Home: vi.fn() };
}

async function wrongSpecifierIcons() {
  return {
    ...(await vi.importActual("./other-icons")),
    Home: vi.fn(),
  };
}

async function branchingIcons() {
  if (flag) return { Home: vi.fn() };
  return {
    ...(await vi.importActual("./icons")),
    Home: vi.fn(),
  };
}

let reassignedIcons = async () => ({
  ...(await vi.importActual("./icons")),
  Home: vi.fn(),
});
reassignedIcons = async () => ({ Home: vi.fn() });

function recursiveIcons(): unknown {
  return recursiveIcons();
}

function* generatorIcons() {
  yield { Home: vi.fn() };
}

const arrowGen = function* () {
  yield { Home: vi.fn() };
};

// Allowed: same-file helpers that plainly return or spread the real module.
vi.mock("./icons", () => allIcons());
vi.mock("./icons", async () => await buildIcons());
vi.mock("./icons", () => {
  return makeIcons();
});
vi.mock("./icons", () => passthroughIcons());
vi.mock("./icons", () => returnConstIcons());
vi.mock("./icons", async () => ({
  ...(await allIcons()),
  Star: vi.fn(),
}));
vi.mock("./icons", async () => {
  const base = await allIcons();
  return { ...base, Star: vi.fn() };
});
vi.mock("./icons", async (importOriginal) => forwardedIcons(importOriginal));
vi.mock("./icons", () => chainedOuter());
jest.mock("./icons-jest", () => syncJestIcons());
jest.mock("./icons-jest", () => ({
  ...syncJestIcons(),
  Star: jest.fn(),
}));

// Reported: helpers that do not plainly preserve the mocked module's exports.
vi.mock("./icons", () => partialIcons());
vi.mock("./icons", () => wrongSpecifierIcons());
vi.mock("./icons", () => branchingIcons());
vi.mock("./icons", () => ({
  ...allIcons(),
  Star: vi.fn(),
}));
vi.mock("./icons", () => reassignedIcons());
vi.mock("./icons", () => recursiveIcons());
vi.mock("./icons", () => generatorIcons());
vi.mock("./icons", () => arrowGen());
vi.mock("./icons", async (importOriginal) => forwardedIcons(...([importOriginal] as const)));
vi.mock("./icons", () => {
  const allIcons = () => ({ Home: vi.fn() });
  return allIcons();
});
vi.mock("./icons", () => unconfiguredIcons());
vi.mock("./icons", () => missingIcons());
