import { jest, test } from "@jest/globals";

jest.mock("./clock", () => ({ default: 4 }));
test("local factory", () => import("./clock"));
