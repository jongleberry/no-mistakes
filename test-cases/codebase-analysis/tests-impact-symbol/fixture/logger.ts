export function log() {}
export class EmptyLogger { static log() {} }
export function consume() { log() }
export class Logger { static log() { log() } }
export class FieldCaller { static log = () => log() }
export const objectCaller = { log() { log() } }
export const arrowCaller = { log: () => log() }
export const unrelatedObject = { log() {} }
export class UnrelatedField { static log = () => {} }
