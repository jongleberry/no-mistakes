export interface Plain { id: string }
export interface Child extends Plain { title: string }
export interface Merged { id: string }
export interface Merged { status?: 'a' }
export type Narrow = { status: 'a' }
export type Index = { [name: string]: string }
export type Mapped = { [K in 'id']: string }
export type Generic<T> = { id: T }
export type Conditional = true extends false ? Plain : Narrow
export type Computed = { [key]: string }
export type LocalAlias = Plain
export interface Inherited extends Narrow { id: string }
export type Renamed = { id: string }
export class Model { status = 'a' }
export enum State { Open, Closed }
export default interface DefaultShape { status: 'a' }
export type Hidden = DefaultShape
export type Cycle = Cycle
export type Method = { status(): 'a' }
export type Invalid = { (): string }
