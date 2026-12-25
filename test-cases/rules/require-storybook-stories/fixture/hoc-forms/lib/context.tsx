import type { ComponentType } from "react";

export const createContext = (Inner: ComponentType) => () => <Inner />;
