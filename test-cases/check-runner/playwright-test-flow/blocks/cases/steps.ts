import { Desk } from "./desk";
import { cleanup } from "external-tools";

export async function finalStep(page) {
  try {
    await page.goto("/reserved");
    await page.goto("/last");
  } finally {
    await cleanup(page);
  }
}

export async function recover(page) {
  try {
    await page.goto("/reserved");
  } catch {
    await page.goto("/last");
    await cleanup(page);
  }
}

export async function alternate(page) {
  if (flag) {
    await page.goto("/reserved");
    await page.goto("/last");
  } else {
    await page.goto("/other");
    await cleanup(page);
  }
}

export async function cases(page) {
  switch (kind) {
    case 1:
      await page.goto("/reserved");
      await page.goto("/last");
      break;
    default:
      await cleanup(page);
  }
}

export async function repeat(page) {
  while (flag) {
    await page.goto("/reserved");
  }
  await cleanup(page);
}

export async function inconsistent(page) {
  await page.goto("/reserved");
  await page.goto("/last");
  if (flag) return page;
  return page.getByRole("link");
}

export async function objectStep(page) {
  const desk = new Desk(page);
  await desk.open();
}

export async function choice(page) {
  if (flag) {
    await page.goto("/left");
  } else {
    await page.goto("/right");
    await cleanup(page);
  }
}

export async function fallthrough(page) {
  switch (kind) {
    case 1:
      await page.goto("/reserved");
    default:
      await page.goto("/last");
      await cleanup(page);
  }
}

export async function phases(page) {
  try {
    await page.goto("/reserved");
  } catch {
    await page.goto("/middle");
  } finally {
    await page.goto("/last");
    await cleanup(page);
  }
}
