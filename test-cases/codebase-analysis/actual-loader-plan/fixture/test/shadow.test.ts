import { vi } from "vitest";
function load(vi: { importActual: (path: string) => void }) {
  vi.importActual("../src/m");
}
const jest = { requireActual: (value: string) => value };
jest.requireActual("../src/m");
declare function getTarget(): string;
const runner = { vi };
runner.vi.importActual(getTarget());
vi.importActual(getTarget());
