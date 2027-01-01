import { Lamp, Shade } from "./lamp"

function preview(View = Lamp) {
  return <View lit />
}
preview(Lamp)
preview(Lamp)
preview(Shade)

const fallback = (View = Lamp) => <View dim />
fallback()
fallback(undefined)

function override(View = Lamp) { return <View override /> }
override(Shade)

function pair(left, View = Shade) { return <View {...left} /> }
pair({}, Lamp)
pair(...unknown)

function unknownValue(View = Lamp) { return <View unknown /> }
unknownValue(choice)
unknownValue(null)

function local(Lamp, undefined) {
  unknownValue(Lamp)
  unknownValue(undefined)
  function preview(View) { return <View shadowed /> }
  preview(Lamp)
}

function unused(View = Lamp) { return <View unused /> }
function reassigned(View) { View = Shade; return <View changed /> }
reassigned(Lamp)

function outer(View) {
  function nested(View) { return <View nested /> }
  nested(Shade)
  return <View outer />
}
outer(Lamp)

const named = function (View) { return <View named /> }
named(Lamp)
named(Shade)
const alias = named
unknownValue(named)
let mutable = View => <View mutable />
mutable(Lamp)
function untouched(View) { return <View.Child /> }
untouched(Lamp)
