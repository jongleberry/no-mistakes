import { test } from "@playwright/test";

test("configured destinations", async () => {
  const local = {
    goto(label: string, destination: string) {
      return destination;
    },
  };
  await local.goto("/blue", "/red");
});
