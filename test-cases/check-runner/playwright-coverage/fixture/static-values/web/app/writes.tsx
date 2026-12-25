import { importedTone, TABLE } from "./ids";

const ANY = { save: "any-member", other: "any-other" };
ANY.save = window.name;

// A write that may not run keeps the strings the name can already have.
export function Mixed({ big, other }: { big: boolean; other: () => string }) {
  let mixed: string;
  if (big) {
    mixed = "mixed-branch";
  } else {
    mixed = other();
  }
  return <button data-testid={mixed} />;
}

export function Braceless({ on, other }: { on: boolean; other: () => string }) {
  let braceless = "braceless-if";
  if (on) braceless = other();
  return <button data-testid={braceless} />;
}

export function Later({ items, other }: { items: string[]; other: () => string }) {
  let callback = "callback-write";
  items.forEach(() => {
    callback = other();
  });
  return <button data-testid={callback} />;
}

export function Fallback({ other }: { other: () => string }) {
  let fallback = "nullish-fallback";
  fallback ??= other();
  return <button data-testid={fallback} />;
}

// A computed key may read any member. The string of a written one is uncertain.
export function Computed({ kind }: { kind: "save" | "other" }) {
  return (
    <form>
      <button data-testid={ANY[kind]} />
      <button data-testid={TABLE[kind]} />
      <button data-testid={importedTone(true)} />
    </form>
  );
}
