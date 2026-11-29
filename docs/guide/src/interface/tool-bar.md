<!-- help-ids: Toolbox, operandi.toolbox.mode, Tool Tabs ; template: panel ; since: 0.1.0 -->
# The tool bar

The tool bar on the left holds the tools of the tab you picked. It has two
modes: **Open** shows each tool's icon and name, and **Compact** shows one
narrow column of icons so the view gets more room, with the tool's
settings popping out only while you use a tool.

## Parts of the tool bar

1. **Transform row** (**Open** only): **Transform**, **Move**, **Rotate**
   and **Scale**, with **Mesh Cleanup...** and **New Mesh** under them.
   Their keys (**Y**, **W**, **E**, **R**) work in both modes.
2. **Tools**: the buttons of the tab you picked. In **Open** each one shows
   its icon and name, with a label above each group. In **Compact** they
   show as one column of icons in the same order, the groups split by a
   small gap. Rest the pointer on an icon to see its name. There is no
   scroll bar in either mode: scroll the tools with the mouse wheel, or
   drag them up and down. A small arrow at the top or bottom means there
   are more tools that way; click it to scroll a page. A button
   without an icon shows its initials.
3. **Tool Tabs**: a strip of tabs on the side facing the views. It shows
   while the pointer is over the tool bar and floats over the edge of the
   view, so the view never moves. It hides again a moment after the
   pointer leaves the tool bar and the strip; a thin line marks the edge
   while it is hidden. On a touch screen or pen tablet, tap that edge to
   show the tabs for a few seconds.
4. **Tool Properties**: the active tool's settings. In **Open** they sit
   under the tools. In **Compact** they open as a popover when you pick a
   tool and stay until you drop the tool. Drag its title strip to move it
   and its bottom-right corner to resize it; it comes back where and how
   big you left it next time. Its circle drops the tool.

Stacked buttons (the ones with a small corner mark) work the same in both
modes: click to use the tool shown, hold the button or right-click it to
pick another one, which then shows on the button.

## Common tasks

### Switch between Open and Compact

1. Choose **Layout > Tool Bar > Compact** (or **Open**).

Switching keeps the tool you are using and the tab you are on. Each layout
remembers its own mode, and layouts saved before the modes existed open in
**Open**. To switch with a key, give **operandi.toolbox.mode compact** and
**operandi.toolbox.mode open** a shortcut in the input map; the command on
its own switches to the other mode.

## Related

- [Interface](window.md)
- [Tool Properties](../panels/tool-properties.md)
