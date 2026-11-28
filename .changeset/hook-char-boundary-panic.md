---
default: patch
closes: [BUG-239]
---

The editor hook no longer crashes on an MCP tool call whose input holds a line starting with multi-byte characters, such as box-drawing or block glyphs. Before, a string of five bytes or more whose fifth byte fell inside a character made the hook fail with "byte index 5 is not a char boundary", and the call was refused as not judged. Such a string is now read like any other.
