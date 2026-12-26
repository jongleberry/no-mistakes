Orders and mailer have identically named stores and test helpers.
Both send.dart and filters.dart use the mailer store. The checkout
library and its parts use Money through a cyclic chain of exports. Neither
the hidden declaration nor a private import belongs to the exported API.
