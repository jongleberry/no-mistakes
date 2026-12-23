import { beforeEach, describe, expect, it } from "vitest";
import { Cart, isFast, testOptions, TIMEOUT } from "./support";

let cart: Cart;
let count = 0;
let list: number[] = [];

beforeEach(() => {
  cart = new Cart();
  count = 0;
  list = [];
});

const together = it.concurrent;
const togetherOptions = { concurrent: true };
const slow = { timeout: 10_000 };
const circular = { ...circular };
let changing = { retry: 1 };
if (isFast) changing = { ...testOptions };

function changesAlone() {
  cart.owner = "Ada";
}

function addsNamed() {
  cart.owner = "Ada"; // report
}

it.concurrent("changes the cart next to other tests", async () => {
  cart.owner = "Ada"; // report
  count++; // report
  await expect(cart.save()).resolves.toBe(true);
});
it.concurrent.each([1, 2])("adds %i", async (id) => {
  cart.add({ id }); // report
});
it.concurrent("runs a named callback", addsNamed);
it["concurrent"]("reads a string key", () => {
  cart.owner = "Ada"; // report
});
together("uses an alias", () => {
  cart.owner = "Ada"; // report
});
it("takes an option", { concurrent: true }, () => {
  cart.owner = "Ada"; // report
});
it("takes an option from elsewhere", { concurrent: isFast }, () => {
  cart.owner = "Ada"; // report
});

describe.concurrent("a concurrent suite", () => {
  it("inherits the mode", () => {
    cart.owner = "Ada"; // report
  });
  it.sequential("leaves the mode", () => {
    cart.owner = "Ada";
  });
  describe.sequential("a sequential suite", () => {
    it("inherits the inner mode", () => {
      cart.owner = "Ada";
    });
  });
});

describe("a suite with an option", { concurrent: true }, () => {
  it("inherits the option", () => {
    cart.owner = "Ada"; // report
  });
  it("leaves the mode", { concurrent: false }, () => {
    cart.owner = "Ada";
  });
  it("leaves the mode by the other option", { sequential: true }, () => {
    cart.owner = "Ada";
  });
});

it("takes unread options", testOptions, () => {
  cart.owner = "Ada"; // report
});
it("takes options of this file", togetherOptions, () => {
  cart.owner = "Ada"; // report
});
it("spreads unread options", { retry: 2, ...testOptions }, () => {
  cart.owner = "Ada"; // report
});
it("spreads options that spread themselves", { ...circular }, () => {
  cart.owner = "Ada"; // report
});
it(
  "takes changed options in the last place",
  () => {
    cart.owner = "Ada"; // report
  },
  changing,
);
it("takes an unread key", { [testOptions.mode]: true }, () => {
  cart.owner = "Ada"; // report
});
describe.concurrent("another concurrent suite", () => {
  it("may stay concurrent", { sequential: isFast }, () => {
    cart.owner = "Ada"; // report
  });
  it("stays concurrent", { sequential: false }, () => {
    cart.owner = "Ada"; // report
  });
  it("leaves the mode after unread options", { ...testOptions, sequential: true }, () => {
    cart.owner = "Ada";
  });
});

it("takes other options of this file", slow, () => {
  cart.owner = "Ada";
});
it("spreads other options of this file", { ...slow, retry: 2 }, () => {
  cart.owner = "Ada";
});
it("spreads the same options twice", { ...slow, ...slow }, () => {
  cart.owner = "Ada";
});
it(
  "takes options in the last place",
  () => {
    cart.owner = "Ada";
  },
  slow,
);
it("takes a timeout", () => {
  cart.owner = "Ada";
}, TIMEOUT);
it("runs a named callback with a timeout", changesAlone, 1000);

it("runs alone", { retry: 2 }, () => {
  cart.owner = "Ada";
  count++;
  expect(count).toBe(1);
});

// An array that the hook assigns again counts as cleanup, also in a concurrent test.
it.concurrent("changes a list", () => {
  list.push(1);
  expect(list).toHaveLength(1);
});
