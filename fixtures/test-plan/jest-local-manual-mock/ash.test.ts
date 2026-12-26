import { jest, test } from "@jest/globals";

jest.mock("./clock");
test("ash", () => import("./clock"));
