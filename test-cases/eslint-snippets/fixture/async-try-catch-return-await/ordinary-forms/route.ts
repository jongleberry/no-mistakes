import { handleRateLimit } from "@app/rate-limit";
import { NextResponse } from "next/server";
import { NextResponse as OtherResponse } from "./responses";
import { loadUsers, respond } from "./users";

export async function GET() {
  try {
    const users = await loadUsers();
    return Response.json(users);
  } catch (error) {
    return handleRateLimit(error);
  }
}

export async function next(request: Request) {
  try {
    if (!request.body) return NextResponse.json({ error: "empty" }, { status: 400 });
    return NextResponse.redirect(await request.text());
  } catch (error) {
    return handleRateLimit(error);
  }
}

export async function parsed(text: string, id: string) {
  try {
    if (!text) return Number(id);
    const value = JSON.parse(text);
    return id ? JSON.stringify(value) : String(value);
  } catch (error) {
    return handleRateLimit(error);
  }
}

export async function stored(text: string) {
  try {
    const value = JSON.parse(text);
    return value;
  } catch (error) {
    return handleRateLimit(error);
  }
}

export async function promised(id: string) {
  try {
    if (!id) return id ? Response.json({}) : loadUsers(); // report
    if (id === "a") return respond.json({}); // report
    if (id === "b") return OtherResponse.json({}); // report
    if (id === "c") return new Response("{}").json(); // report
    if (id === "d") return Response["clone"](); // report
    if (id === "e") return JSON.parse(id).load(); // report
    return loadUsers(); // report
  } catch (error) {
    return handleRateLimit(error);
  }
}

export async function shadowed(Response: { json(value: unknown): Promise<unknown> }) {
  try {
    return Response.json({}); // report
  } catch (error) {
    return handleRateLimit(error);
  }
}

export async function revived(text: string) {
  try {
    if (!text) return JSON.parse("[]");
    return JSON.parse(text, (key, value) => (key ? value : loadUsers())); // report
  } catch (error) {
    return handleRateLimit(error);
  }
}
