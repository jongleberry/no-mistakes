"use client";

import { loadUser } from "./user";

export function Widget() {
  loadUser();
  return <div />;
}
