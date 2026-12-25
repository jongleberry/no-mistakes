import { lazy, type ComponentType, type ReactNode } from "react";
import { CleanSiblingButton } from "./named/buttons";

type Shared = { default: ComponentType<{ children?: ReactNode }> };

// Vite loads every match.
const modules = import.meta.glob<Shared>("./ui/*.tsx", { eager: true });
const Action = modules["./ui/action-button.tsx"].default;

// Control: the same through import().
const Lazy = lazy(() => import("./lazy/lazy-button"));

// Named import glob: only PickedButton escapes.
export const named = import.meta.glob("./named/*.tsx", { import: "PickedButton" });

// Non-code asset glob: stays quiet.
export const icons = import.meta.glob("./icons/*.svg");

export function Page() {
  return (
    <div>
      <Action><a href="/items">Items</a></Action>
      <Lazy><a href="/items">Items</a></Lazy>
      <CleanSiblingButton>Save</CleanSiblingButton>
    </div>
  );
}
