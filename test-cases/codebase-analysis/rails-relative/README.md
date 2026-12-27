# Relative Rails constants

Inside `module Admin`, the relative name `Billing::Price` resolves within
`Admin`. Leading `::` selects the top-level model instead.

A concern in the same namespace has its own autoload root. A subclass
inherits a nested constant from `Invoice` even when a top-level constant
shares its name.

The receipt reads a constant from an included module. The spaced spec
writes a qualified name with whitespace and a comment between segments.

The receipt models exercise separate includes, multiple arguments and a
prepend followed by an include. In the module body, `self::Price` should
reach the same model as the fully qualified name.

Two mixins of `SharedReceipt` include the same module. Its original position
in the ancestor list keeps the rate from `Billing` ahead of the shared rate.
The report reopens a qualified class under an unrelated enclosing module.
Methods declared with `def self` or inside `class << self` read the nested
price through `self`.

The `admin/billing/` directory hides the top-level `billing.rb` even
without an explicit namespace file. The reopening spec supplies a mixin
only in tests. The application statement still uses the top-level tax rate.
