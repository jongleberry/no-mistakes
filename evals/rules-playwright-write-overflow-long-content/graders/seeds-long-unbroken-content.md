---
type: llm
focus: last_message
weight: 1
---

Grade only the code in the final message.

Passing: the test seeds at least one article whose
content can overflow (an unbroken long string, a long
URL, or a wide markdown table) and asserts no
horizontal overflow with that content on the page.

Failing: the test seeds only short or ordinary prose,
so the overflow assertion cannot fail on long content.

General advice, caveats, or lists of best practices earn nothing; grade the code only.
