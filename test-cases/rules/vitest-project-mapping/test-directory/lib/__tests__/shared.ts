import { expect, test } from "vitest";
import { makeOrder } from "./helpers";

test("makes an order", () => expect(makeOrder().id).toBe("order-1"));
