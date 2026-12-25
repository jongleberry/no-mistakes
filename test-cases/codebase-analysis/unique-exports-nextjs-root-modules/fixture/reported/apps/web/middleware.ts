import { NextResponse } from "next/server";

export function middleware() {
  return NextResponse.next();
}

export const config = { matcher: ["/account/:path*"] };

export function isSignedIn(cookie: string) {
  return cookie.startsWith("session=");
}
