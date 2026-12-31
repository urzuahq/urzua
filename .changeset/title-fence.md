---
default: patch
closes: [BUG-332]
---
A line that starts with an inline span of three backticks, or a fence indented by four spaces or a tab, no longer counts as the start of a code block that runs on over the lines after it. Before, `filename.title-consistency` could take a line of a code sample for the title or miss a real title, a revision log could be reported missing, and a citation, a link, a checklist item, a checkbox or a table after such a line was not read. A code block in a list item or a quote now ends with that item or quote when nobody closed it, so the items after it are read, and a closing line further left than the list item closes it. A closing line four or more columns to the right of the opening line no longer closes the block, as CommonMark has it: the block runs on to the next closing line. A record with any of these can therefore get findings that were hidden before, and loses those that came from inside a code block.
