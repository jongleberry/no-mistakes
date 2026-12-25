import * as Library from "react";
import { createContext as reactContext } from "react";
import { createContext as storeContext } from "view-store";
import { createContext } from "../lib/context";

const Theme = () => <p />;

export const AliasContext = reactContext(Theme);
export const NamespaceContext = Library.createContext(Theme);
export const OwnContext = createContext(Theme);
export const StoreContext = storeContext(Theme);
