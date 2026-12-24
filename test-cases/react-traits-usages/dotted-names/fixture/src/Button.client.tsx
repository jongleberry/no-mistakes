"use client";

export function Button({ label }: { label: string }) {
  return <button onClick={() => fetch("/api/save")}>{label}</button>;
}
