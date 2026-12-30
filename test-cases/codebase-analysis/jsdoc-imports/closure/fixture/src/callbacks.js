/** @import * as tone from "./tones" */
/** @param {function(tone.Ink)} cb */
export function sign(cb) {}
/** @param {function(new:tone.Brush)} cb */
export function create(cb) {}
/** @param {function(this:tone.Paper): tone.Wash} cb */
export function soak(cb) {}
/** @param {function(...tone.Edge)} cb */
export function frame(cb) {}
/** @param {Array.<function(tone.Shade=): void>|null} [cb] the list */
export function tint(cb) {}
/** @param {function(tone.Blend)=} cb */
export function mix(cb) {}
/** @param {function(tone.Mist, *): tone.Pool} cb */
export function spray(cb) {}
