import { expect, test } from "../fixtures.mts";
import { actHelper, actIf, actLoop, actStep, actSwitch, actTry, assertHelper, assertIf, assertLoop, assertStep, assertSwitch, assertTry } from "../helpers/uncertain.mts";

const ITEMS = ["a", "b"];
declare const project: string;

test("assertion if in if", async ({ page, isMobile }) => {
  await page.goto("/orders");
  if (isMobile) {
    if (isMobile) {
      await expect(page.getByRole("heading")).toBeVisible();
    }
  }
  await page.goto("/invoices");
  await expect(page.getByRole("heading")).toBeVisible();
  await page.getByRole("button").click();
});

test("assertion if in switch", async ({ page, isMobile }) => {
  await page.goto("/orders");
  if (isMobile) {
    switch (project) {
      case "a":
        await expect(page.getByRole("heading")).toBeVisible();
        break;
    }
  }
  await page.goto("/invoices");
  await expect(page.getByRole("heading")).toBeVisible();
  await page.getByRole("button").click();
});

test("assertion if in loop", async ({ page, isMobile }) => {
  await page.goto("/orders");
  if (isMobile) {
    for (const item of ITEMS) {
      await expect(page.getByRole("heading")).toBeVisible();
    }
  }
  await page.goto("/invoices");
  await expect(page.getByRole("heading")).toBeVisible();
  await page.getByRole("button").click();
});

test("assertion if in try", async ({ page, isMobile }) => {
  await page.goto("/orders");
  if (isMobile) {
    try {
      await expect(page.getByRole("heading")).toBeVisible();
    } catch {
      void 0;
    }
  }
  await page.goto("/invoices");
  await expect(page.getByRole("heading")).toBeVisible();
  await page.getByRole("button").click();
});

test("assertion if in helper", async ({ page, isMobile }) => {
  await page.goto("/orders");
  if (isMobile) {
    await assertHelper(page, isMobile);
  }
  await page.goto("/invoices");
  await expect(page.getByRole("heading")).toBeVisible();
  await page.getByRole("button").click();
});

test("assertion if in step", async ({ page, isMobile }) => {
  await page.goto("/orders");
  if (isMobile) {
    await test.step("inner", async () => {
      await expect(page.getByRole("heading")).toBeVisible();
    });
  }
  await page.goto("/invoices");
  await expect(page.getByRole("heading")).toBeVisible();
  await page.getByRole("button").click();
});

test("assertion switch in if", async ({ page, isMobile }) => {
  await page.goto("/orders");
  switch (project) {
    case "a":
      if (isMobile) {
        await expect(page.getByRole("heading")).toBeVisible();
      }
      break;
  }
  await page.goto("/invoices");
  await expect(page.getByRole("heading")).toBeVisible();
  await page.getByRole("button").click();
});

test("assertion switch in switch", async ({ page, isMobile }) => {
  await page.goto("/orders");
  switch (project) {
    case "a":
      switch (project) {
        case "a":
          await expect(page.getByRole("heading")).toBeVisible();
          break;
      }
      break;
  }
  await page.goto("/invoices");
  await expect(page.getByRole("heading")).toBeVisible();
  await page.getByRole("button").click();
});

test("assertion switch in loop", async ({ page, isMobile }) => {
  await page.goto("/orders");
  switch (project) {
    case "a":
      for (const item of ITEMS) {
        await expect(page.getByRole("heading")).toBeVisible();
      }
      break;
  }
  await page.goto("/invoices");
  await expect(page.getByRole("heading")).toBeVisible();
  await page.getByRole("button").click();
});

test("assertion switch in try", async ({ page, isMobile }) => {
  await page.goto("/orders");
  switch (project) {
    case "a":
      try {
        await expect(page.getByRole("heading")).toBeVisible();
      } catch {
        void 0;
      }
      break;
  }
  await page.goto("/invoices");
  await expect(page.getByRole("heading")).toBeVisible();
  await page.getByRole("button").click();
});

test("assertion switch in helper", async ({ page, isMobile }) => {
  await page.goto("/orders");
  switch (project) {
    case "a":
      await assertHelper(page, isMobile);
      break;
  }
  await page.goto("/invoices");
  await expect(page.getByRole("heading")).toBeVisible();
  await page.getByRole("button").click();
});

test("assertion switch in step", async ({ page, isMobile }) => {
  await page.goto("/orders");
  switch (project) {
    case "a":
      await test.step("inner", async () => {
        await expect(page.getByRole("heading")).toBeVisible();
      });
      break;
  }
  await page.goto("/invoices");
  await expect(page.getByRole("heading")).toBeVisible();
  await page.getByRole("button").click();
});

test("assertion loop in if", async ({ page, isMobile }) => {
  await page.goto("/orders");
  for (const item of ITEMS) {
    if (isMobile) {
      await expect(page.getByRole("heading")).toBeVisible();
    }
  }
  await page.goto("/invoices");
  await expect(page.getByRole("heading")).toBeVisible();
  await page.getByRole("button").click();
});

test("assertion loop in switch", async ({ page, isMobile }) => {
  await page.goto("/orders");
  for (const item of ITEMS) {
    switch (project) {
      case "a":
        await expect(page.getByRole("heading")).toBeVisible();
        break;
    }
  }
  await page.goto("/invoices");
  await expect(page.getByRole("heading")).toBeVisible();
  await page.getByRole("button").click();
});

test("assertion loop in loop", async ({ page, isMobile }) => {
  await page.goto("/orders");
  for (const item of ITEMS) {
    for (const item of ITEMS) {
      await expect(page.getByRole("heading")).toBeVisible();
    }
  }
  await page.goto("/invoices");
  await expect(page.getByRole("heading")).toBeVisible();
  await page.getByRole("button").click();
});

test("assertion loop in try", async ({ page, isMobile }) => {
  await page.goto("/orders");
  for (const item of ITEMS) {
    try {
      await expect(page.getByRole("heading")).toBeVisible();
    } catch {
      void 0;
    }
  }
  await page.goto("/invoices");
  await expect(page.getByRole("heading")).toBeVisible();
  await page.getByRole("button").click();
});

test("assertion loop in helper", async ({ page, isMobile }) => {
  await page.goto("/orders");
  for (const item of ITEMS) {
    await assertHelper(page, isMobile);
  }
  await page.goto("/invoices");
  await expect(page.getByRole("heading")).toBeVisible();
  await page.getByRole("button").click();
});

test("assertion loop in step", async ({ page, isMobile }) => {
  await page.goto("/orders");
  for (const item of ITEMS) {
    await test.step("inner", async () => {
      await expect(page.getByRole("heading")).toBeVisible();
    });
  }
  await page.goto("/invoices");
  await expect(page.getByRole("heading")).toBeVisible();
  await page.getByRole("button").click();
});

test("assertion try in if", async ({ page, isMobile }) => {
  await page.goto("/orders");
  try {
    if (isMobile) {
      await expect(page.getByRole("heading")).toBeVisible();
    }
  } catch {
    void 0;
  }
  await page.goto("/invoices");
  await expect(page.getByRole("heading")).toBeVisible();
  await page.getByRole("button").click();
});

test("assertion try in switch", async ({ page, isMobile }) => {
  await page.goto("/orders");
  try {
    switch (project) {
      case "a":
        await expect(page.getByRole("heading")).toBeVisible();
        break;
    }
  } catch {
    void 0;
  }
  await page.goto("/invoices");
  await expect(page.getByRole("heading")).toBeVisible();
  await page.getByRole("button").click();
});

test("assertion try in loop", async ({ page, isMobile }) => {
  await page.goto("/orders");
  try {
    for (const item of ITEMS) {
      await expect(page.getByRole("heading")).toBeVisible();
    }
  } catch {
    void 0;
  }
  await page.goto("/invoices");
  await expect(page.getByRole("heading")).toBeVisible();
  await page.getByRole("button").click();
});

test("assertion try in try", async ({ page, isMobile }) => {
  await page.goto("/orders");
  try {
    try {
      await expect(page.getByRole("heading")).toBeVisible();
    } catch {
      void 0;
    }
  } catch {
    void 0;
  }
  await page.goto("/invoices");
  await expect(page.getByRole("heading")).toBeVisible();
  await page.getByRole("button").click();
});

test("assertion try in helper", async ({ page, isMobile }) => {
  await page.goto("/orders");
  try {
    await assertHelper(page, isMobile);
  } catch {
    void 0;
  }
  await page.goto("/invoices");
  await expect(page.getByRole("heading")).toBeVisible();
  await page.getByRole("button").click();
});

test("assertion try in step", async ({ page, isMobile }) => {
  await page.goto("/orders");
  try {
    await test.step("inner", async () => {
      await expect(page.getByRole("heading")).toBeVisible();
    });
  } catch {
    void 0;
  }
  await page.goto("/invoices");
  await expect(page.getByRole("heading")).toBeVisible();
  await page.getByRole("button").click();
});

test("assertion helper in if", async ({ page, isMobile }) => {
  await page.goto("/orders");
  await assertIf(page, isMobile);
  await page.goto("/invoices");
  await expect(page.getByRole("heading")).toBeVisible();
  await page.getByRole("button").click();
});

test("assertion helper in switch", async ({ page, isMobile }) => {
  await page.goto("/orders");
  await assertSwitch(page, project);
  await page.goto("/invoices");
  await expect(page.getByRole("heading")).toBeVisible();
  await page.getByRole("button").click();
});

test("assertion helper in loop", async ({ page, isMobile }) => {
  await page.goto("/orders");
  await assertLoop(page);
  await page.goto("/invoices");
  await expect(page.getByRole("heading")).toBeVisible();
  await page.getByRole("button").click();
});

test("assertion helper in try", async ({ page, isMobile }) => {
  await page.goto("/orders");
  await assertTry(page);
  await page.goto("/invoices");
  await expect(page.getByRole("heading")).toBeVisible();
  await page.getByRole("button").click();
});

test("assertion helper in helper", async ({ page, isMobile }) => {
  await page.goto("/orders");
  await assertHelper(page, isMobile);
  await page.goto("/invoices");
  await expect(page.getByRole("heading")).toBeVisible();
  await page.getByRole("button").click();
});

test("assertion helper in step", async ({ page, isMobile }) => {
  await page.goto("/orders");
  await assertStep(page, test);
  await page.goto("/invoices");
  await expect(page.getByRole("heading")).toBeVisible();
  await page.getByRole("button").click();
});

test("assertion step in if", async ({ page, isMobile }) => {
  await page.goto("/orders");
  await test.step("outer", async () => {
    if (isMobile) {
      await expect(page.getByRole("heading")).toBeVisible();
    }
  });
  await page.goto("/invoices");
  await expect(page.getByRole("heading")).toBeVisible();
  await page.getByRole("button").click();
});

test("assertion step in switch", async ({ page, isMobile }) => {
  await page.goto("/orders");
  await test.step("outer", async () => {
    switch (project) {
      case "a":
        await expect(page.getByRole("heading")).toBeVisible();
        break;
    }
  });
  await page.goto("/invoices");
  await expect(page.getByRole("heading")).toBeVisible();
  await page.getByRole("button").click();
});

test("assertion step in loop", async ({ page, isMobile }) => {
  await page.goto("/orders");
  await test.step("outer", async () => {
    for (const item of ITEMS) {
      await expect(page.getByRole("heading")).toBeVisible();
    }
  });
  await page.goto("/invoices");
  await expect(page.getByRole("heading")).toBeVisible();
  await page.getByRole("button").click();
});

test("assertion step in try", async ({ page, isMobile }) => {
  await page.goto("/orders");
  await test.step("outer", async () => {
    try {
      await expect(page.getByRole("heading")).toBeVisible();
    } catch {
      void 0;
    }
  });
  await page.goto("/invoices");
  await expect(page.getByRole("heading")).toBeVisible();
  await page.getByRole("button").click();
});

test("assertion step in helper", async ({ page, isMobile }) => {
  await page.goto("/orders");
  await test.step("outer", async () => {
    await assertHelper(page, isMobile);
  });
  await page.goto("/invoices");
  await expect(page.getByRole("heading")).toBeVisible();
  await page.getByRole("button").click();
});

test("assertion step in step", async ({ page, isMobile }) => {
  await page.goto("/orders");
  await test.step("outer", async () => {
    await test.step("inner", async () => {
      await expect(page.getByRole("heading")).toBeVisible();
    });
  });
  await page.goto("/invoices");
  await expect(page.getByRole("heading")).toBeVisible();
  await page.getByRole("button").click();
});

