export interface NamespaceTarget { n: number; }
export interface NamespaceIndexed { i: number; }
export interface NamespaceAngle { a: number; }
export interface NamespaceGeneric<T> { g: T; }
export namespace NamespaceSub { export interface Inner { field: string; } }
export interface NamespaceTemplate { t: string; }
export interface NamespaceTemplateIndexed { ti: string; }
export interface NamespaceTemplateTypeof { tt: string; }
export interface NamespaceUnused { u: number; }
