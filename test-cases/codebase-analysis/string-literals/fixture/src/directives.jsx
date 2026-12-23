"use client";

export function action() {
  "use server";
  return "use server";
}
export const notADirective = () => {
  const ready = true;
  ("use client");
  return ready;
};
