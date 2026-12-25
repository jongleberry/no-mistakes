import { expect, it } from "vitest";
import { invoice } from "./index";

it("names the invoice", () => expect(invoice()).toBe("invoice"));
