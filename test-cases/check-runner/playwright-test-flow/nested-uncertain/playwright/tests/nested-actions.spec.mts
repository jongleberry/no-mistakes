import { expect, test } from "../fixtures.mts";
import { actHelper, actIf, actLoop, actStep, actSwitch, actTry, assertHelper, assertIf, assertLoop, assertStep, assertSwitch, assertTry } from "../helpers/uncertain.mts";

const ITEMS = ["a", "b"];
declare const project: string;

test("action if in if", async ({ page, isMobile }) => {
  await page.goto("/orders");
  await expect(page.getByRole("heading")).toBeVisible();
  if (isMobile) {
    if (isMobile) {
      await page.getByRole("button").click();
    }
  }
});

test("action if in switch", async ({ page, isMobile }) => {
  await page.goto("/orders");
  await expect(page.getByRole("heading")).toBeVisible();
  if (isMobile) {
    switch (project) {
      case "a":
        await page.getByRole("button").click();
        break;
    }
  }
});

test("action if in loop", async ({ page, isMobile }) => {
  await page.goto("/orders");
  await expect(page.getByRole("heading")).toBeVisible();
  if (isMobile) {
    for (const item of ITEMS) {
      await page.getByRole("button").click();
    }
  }
});

test("action if in try", async ({ page, isMobile }) => {
  await page.goto("/orders");
  await expect(page.getByRole("heading")).toBeVisible();
  if (isMobile) {
    try {
      await page.getByRole("button").click();
    } catch {
      void 0;
    }
  }
});

test("action if in helper", async ({ page, isMobile }) => {
  await page.goto("/orders");
  await expect(page.getByRole("heading")).toBeVisible();
  if (isMobile) {
    await actHelper(page, isMobile);
  }
});

test("action if in step", async ({ page, isMobile }) => {
  await page.goto("/orders");
  await expect(page.getByRole("heading")).toBeVisible();
  if (isMobile) {
    await test.step("inner", async () => {
      await page.getByRole("button").click();
    });
  }
});

test("action switch in if", async ({ page, isMobile }) => {
  await page.goto("/orders");
  await expect(page.getByRole("heading")).toBeVisible();
  switch (project) {
    case "a":
      if (isMobile) {
        await page.getByRole("button").click();
      }
      break;
  }
});

test("action switch in switch", async ({ page, isMobile }) => {
  await page.goto("/orders");
  await expect(page.getByRole("heading")).toBeVisible();
  switch (project) {
    case "a":
      switch (project) {
        case "a":
          await page.getByRole("button").click();
          break;
      }
      break;
  }
});

test("action switch in loop", async ({ page, isMobile }) => {
  await page.goto("/orders");
  await expect(page.getByRole("heading")).toBeVisible();
  switch (project) {
    case "a":
      for (const item of ITEMS) {
        await page.getByRole("button").click();
      }
      break;
  }
});

test("action switch in try", async ({ page, isMobile }) => {
  await page.goto("/orders");
  await expect(page.getByRole("heading")).toBeVisible();
  switch (project) {
    case "a":
      try {
        await page.getByRole("button").click();
      } catch {
        void 0;
      }
      break;
  }
});

test("action switch in helper", async ({ page, isMobile }) => {
  await page.goto("/orders");
  await expect(page.getByRole("heading")).toBeVisible();
  switch (project) {
    case "a":
      await actHelper(page, isMobile);
      break;
  }
});

test("action switch in step", async ({ page, isMobile }) => {
  await page.goto("/orders");
  await expect(page.getByRole("heading")).toBeVisible();
  switch (project) {
    case "a":
      await test.step("inner", async () => {
        await page.getByRole("button").click();
      });
      break;
  }
});

test("action loop in if", async ({ page, isMobile }) => {
  await page.goto("/orders");
  await expect(page.getByRole("heading")).toBeVisible();
  for (const item of ITEMS) {
    if (isMobile) {
      await page.getByRole("button").click();
    }
  }
});

test("action loop in switch", async ({ page, isMobile }) => {
  await page.goto("/orders");
  await expect(page.getByRole("heading")).toBeVisible();
  for (const item of ITEMS) {
    switch (project) {
      case "a":
        await page.getByRole("button").click();
        break;
    }
  }
});

test("action loop in loop", async ({ page, isMobile }) => {
  await page.goto("/orders");
  await expect(page.getByRole("heading")).toBeVisible();
  for (const item of ITEMS) {
    for (const item of ITEMS) {
      await page.getByRole("button").click();
    }
  }
});

test("action loop in try", async ({ page, isMobile }) => {
  await page.goto("/orders");
  await expect(page.getByRole("heading")).toBeVisible();
  for (const item of ITEMS) {
    try {
      await page.getByRole("button").click();
    } catch {
      void 0;
    }
  }
});

test("action loop in helper", async ({ page, isMobile }) => {
  await page.goto("/orders");
  await expect(page.getByRole("heading")).toBeVisible();
  for (const item of ITEMS) {
    await actHelper(page, isMobile);
  }
});

test("action loop in step", async ({ page, isMobile }) => {
  await page.goto("/orders");
  await expect(page.getByRole("heading")).toBeVisible();
  for (const item of ITEMS) {
    await test.step("inner", async () => {
      await page.getByRole("button").click();
    });
  }
});

test("action try in if", async ({ page, isMobile }) => {
  await page.goto("/orders");
  await expect(page.getByRole("heading")).toBeVisible();
  try {
    if (isMobile) {
      await page.getByRole("button").click();
    }
  } catch {
    void 0;
  }
});

test("action try in switch", async ({ page, isMobile }) => {
  await page.goto("/orders");
  await expect(page.getByRole("heading")).toBeVisible();
  try {
    switch (project) {
      case "a":
        await page.getByRole("button").click();
        break;
    }
  } catch {
    void 0;
  }
});

test("action try in loop", async ({ page, isMobile }) => {
  await page.goto("/orders");
  await expect(page.getByRole("heading")).toBeVisible();
  try {
    for (const item of ITEMS) {
      await page.getByRole("button").click();
    }
  } catch {
    void 0;
  }
});

test("action try in try", async ({ page, isMobile }) => {
  await page.goto("/orders");
  await expect(page.getByRole("heading")).toBeVisible();
  try {
    try {
      await page.getByRole("button").click();
    } catch {
      void 0;
    }
  } catch {
    void 0;
  }
});

test("action try in helper", async ({ page, isMobile }) => {
  await page.goto("/orders");
  await expect(page.getByRole("heading")).toBeVisible();
  try {
    await actHelper(page, isMobile);
  } catch {
    void 0;
  }
});

test("action try in step", async ({ page, isMobile }) => {
  await page.goto("/orders");
  await expect(page.getByRole("heading")).toBeVisible();
  try {
    await test.step("inner", async () => {
      await page.getByRole("button").click();
    });
  } catch {
    void 0;
  }
});

test("action helper in if", async ({ page, isMobile }) => {
  await page.goto("/orders");
  await expect(page.getByRole("heading")).toBeVisible();
  await actIf(page, isMobile);
});

test("action helper in switch", async ({ page, isMobile }) => {
  await page.goto("/orders");
  await expect(page.getByRole("heading")).toBeVisible();
  await actSwitch(page, project);
});

test("action helper in loop", async ({ page, isMobile }) => {
  await page.goto("/orders");
  await expect(page.getByRole("heading")).toBeVisible();
  await actLoop(page);
});

test("action helper in try", async ({ page, isMobile }) => {
  await page.goto("/orders");
  await expect(page.getByRole("heading")).toBeVisible();
  await actTry(page);
});

test("action helper in helper", async ({ page, isMobile }) => {
  await page.goto("/orders");
  await expect(page.getByRole("heading")).toBeVisible();
  await actHelper(page, isMobile);
});

test("action helper in step", async ({ page, isMobile }) => {
  await page.goto("/orders");
  await expect(page.getByRole("heading")).toBeVisible();
  await actStep(page, test);
});

test("action step in if", async ({ page, isMobile }) => {
  await page.goto("/orders");
  await expect(page.getByRole("heading")).toBeVisible();
  await test.step("outer", async () => {
    if (isMobile) {
      await page.getByRole("button").click();
    }
  });
});

test("action step in switch", async ({ page, isMobile }) => {
  await page.goto("/orders");
  await expect(page.getByRole("heading")).toBeVisible();
  await test.step("outer", async () => {
    switch (project) {
      case "a":
        await page.getByRole("button").click();
        break;
    }
  });
});

test("action step in loop", async ({ page, isMobile }) => {
  await page.goto("/orders");
  await expect(page.getByRole("heading")).toBeVisible();
  await test.step("outer", async () => {
    for (const item of ITEMS) {
      await page.getByRole("button").click();
    }
  });
});

test("action step in try", async ({ page, isMobile }) => {
  await page.goto("/orders");
  await expect(page.getByRole("heading")).toBeVisible();
  await test.step("outer", async () => {
    try {
      await page.getByRole("button").click();
    } catch {
      void 0;
    }
  });
});

test("action step in helper", async ({ page, isMobile }) => {
  await page.goto("/orders");
  await expect(page.getByRole("heading")).toBeVisible();
  await test.step("outer", async () => {
    await actHelper(page, isMobile);
  });
});

test("action step in step", async ({ page, isMobile }) => {
  await page.goto("/orders");
  await expect(page.getByRole("heading")).toBeVisible();
  await test.step("outer", async () => {
    await test.step("inner", async () => {
      await page.getByRole("button").click();
    });
  });
});

