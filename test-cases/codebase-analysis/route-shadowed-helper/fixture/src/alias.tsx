import { redirect } from "next/navigation";

function path() {
  return "/admin";
}

const adminPath = path;

export function openAdmin() {
  const path = "/public";
  console.info("not opened:", path);
  redirect(adminPath());
}
