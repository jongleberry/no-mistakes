# Rails constant references

A change to the top-level `Price` should reach both the requiring spec and
the one using Rails autoloading. A nested `Admin::Price`, a second application
and text that mentions the name exercise the boundaries of that match.

The value spec reads `Price::DEFAULT` without a bare reference to `Price`.
The explicit `Admin` namespace owns the prefixes in the qualified read,
class reopening and assignment, even when the final constant has no file.
