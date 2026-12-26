import { jest, test } from "@jest/globals";

jest.mock("./clock");
test("fern", () => import("./clock"));
