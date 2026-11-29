<!-- help-ids: Toolbox, operandi.toolbox.mode, operandi.toolbox.pinTabs, Tool Tabs ; template: panel ; since: 0.1.0 -->
# The tool bar

The tool bar on the left holds the tools of the tab you picked. It has
three modes. **Open** shows each tool's icon and name. **Compact** shows
one narrow column of icons, so the view gets more room, and the tool's
settings pop out only while you use a tool. **Collapsed** shows only the
tabs; a tab opens its tools beside it.

## Parts of the tool bar

1. **Transform row** (**Open** only): **Transform**, **Move**, **Rotate**
   and **Scale**, with **Mesh Cleanup...** and **New Mesh** under them.
   Their keys (**Y**, **W**, **E**, **R**) work in every mode.
2. **Tools**: the buttons of the tab you picked. In **Open** each one shows
   its icon and name, with a label above each group. In **Compact** they
   show as one column of icons in the same order, the groups split by a
   small gap. Rest the pointer on an icon to see its name. There is no
   scroll bar in either mode: scroll the tools with the mouse wheel, or
   drag them up and down. A small arrow at the top or bottom means there
   are more tools that way; click it to scroll a page. A button
   without an icon shows its initials.
3. **Tool Tabs**: a strip of tabs on the side facing the views. In
   **Open** and **Compact** it shows while the pointer is over the tool
   bar and floats over the edge of the view, so the view never moves. It
   hides again a moment after the pointer leaves the tool bar and the
   strip. The tabs start just under the view's header row. On a touch
   screen or pen tablet, tap the tool bar's edge to show the tabs for a few
   seconds. In **Collapsed** the strip is all of the tool bar: it always shows,
   floating over the view's left edge, and the view takes the full width.
4. **Side tab**: a small rounded tab sticking out of the tool bar's edge
   (or the tab strip's, while it shows) at mid-height, always there. Its
   in arrow makes the tool bar narrower (**Open**, then **Compact**, then
   **Collapsed**) and its out arrow wider again. Below them, in **Open**
   and **Compact**, the pin dot pins the tabs so they stay showing; it
   lights up while they are pinned. Click it again to let them hide.
6. **Tool Properties**: the active tool's settings. In **Open** they sit
   under the tools. In **Compact** they open as a popover when you pick a
   tool and stay until you drop the tool. Drag its title strip to move it
   and its bottom-right corner to resize it; it comes back where and how
   big you left it, even after a restart. Its circle drops the tool.
   **Collapsed** uses the same popover.

Stacked buttons (the ones with a small corner mark) work the same in every
mode: click to use the tool shown, hold the button or right-click it to
pick another one, which then shows on the button.

## Common tasks

### Switch modes

- Click the arrows on the side tab, or
- choose **Layout > Tool Bar > Open**, **Compact** or **Collapsed**, or
- drag the tool bar's edge toward the view's side: past its narrowest
  **Open** width it snaps to **Compact**, and further in to
  **Collapsed**. Drag outward to go back, or
- double-click the tool bar's edge to switch to **Collapsed**, and the
  strip's outer edge to go back to the mode you had.

Switching keeps the tool you are using and the tab you are on. Each layout
remembers its own mode, and layouts saved before the modes existed open in
**Open**. To switch with a key, give **operandi.toolbox.mode** with
**open**, **compact** or **collapsed** a shortcut in the input map; the
command on its own steps to the next mode.

### Use a tool from the Collapsed tool bar

1. Point at a tab (or click it). Its tools open beside the strip, one per
   row with icon and name, under the same group headers as in **Open**.
2. Click a tool. The pop-out closes and the tool's **Tool Properties**
   open in their popover, which stays until you drop the tool.

If you move away without picking a tool, the pop-out closes.

### Keep Tool Properties in a panel of its own

If you'd rather have **Tool Properties** somewhere fixed, add it as a
panel: click **+** on the panel group beside **Items** and choose **Tool
Properties**. You can tear that tab off, dock it or float it like any
other panel. While it is anywhere in the layout, the tool bar shows no
Tool Properties in any mode: no section under the tools in **Open**, no
popover in **Compact**, and in **Collapsed** the tab's pop-out shows just
the tools and closes when you pick one. Picking a tool never switches
tabs to bring the panel forward. Close the panel to get the tool bar's
own Tool Properties back.

### Change the timings

**Preferences > Defaults > UI** has three settings for the tool bar:

| Setting | What it does | Default |
| --- | --- | --- |
| **Tool Tab Hide Delay** | How long the tabs stay after the pointer leaves the tool bar. **Never** keeps them showing, as the pin dot does. | 0.35 s |
| **Compact Tool Name Delay** | How soon a tool in the **Compact** tool bar shows its name. | 250 ms |
| **Button Stack Hold Time** | How long to hold a stacked button before its list opens. | 350 ms |

## Related

- [Interface](window.md)
- [Tool Properties](../panels/tool-properties.md)
