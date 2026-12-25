"use server";

export function save() {
  fetch("/api/save", { method: "POST" });
}
