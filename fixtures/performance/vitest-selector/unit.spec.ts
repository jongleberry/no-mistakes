import { test } from "vitest"
import { page } from "@vitest/browser/context"

test("save", async () => {
  await page.getByTestId("save").click()
})
