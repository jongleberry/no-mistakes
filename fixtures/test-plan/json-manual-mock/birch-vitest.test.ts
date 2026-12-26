import { expect, test, vi } from "vitest";
import meadow from "./meadow";

vi.mock("./meadow");
test("birch vitest ts precedence", () => expect(meadow.slots).toBe(2));
