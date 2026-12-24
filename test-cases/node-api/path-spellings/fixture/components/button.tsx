"use client";

export function Button({ label }: { label: string }) {
  return (
    <button data-testid="buy" onClick={() => fetch("/api/orders")}>
      {label}
    </button>
  );
}
