import { redirect } from "next/navigation";

function path() {
  return "/admin";
}

const adminPath = path;

export function openAdmin(path: string) {
  console.info("opened from:", path);
  redirect(adminPath());
}
