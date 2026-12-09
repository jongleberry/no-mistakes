For `version-pin-consistency`, a missing, unreadable, or malformed declared
comparison source outside the selected file set for a selected anchor, or a
selected anchor that cannot be read as UTF-8, follows `unanalyzable` (`report`
by default, `advise`, or `ignore`). This includes actual read failures on the
selected anchor. A valid comparison source outside the selected file set still
supplies the pin; definite mismatches remain failures.
