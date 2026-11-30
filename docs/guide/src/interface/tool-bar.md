<!-- help-ids: Toolbox, operandi.toolbox.mode, Tool Tabs ; template: panel ; since: 0.1.0 -->
# The tool bar

The tool bar on the left holds the tools of the tab you picked. It has
three modes. **Open** shows each tool's icon and name. **Compact** shows
one narrow column of icons, so the view gets more room, and the tool's
settings pop out only while you use a tool. **Collapsed** shows only the
tabs; a tab opens its tools as a grid of icons beside it.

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
   without an icon shows its initials. **Compact** leaves the keys off
   its buttons; to show them, open the tab's form in the **Form Editor**
   and turn on **Keys in Compact**.
3. **Tool Tabs**: a strip of tabs on the side facing the views. In
   **Open** and **Compact** it shows while the pointer is over the tool
   bar and floats over the edge of the view, so the view never moves. It
   can also hide a moment after the pointer leaves the tool bar and the
   strip, leaving a thin line at the bar's edge: turn on **Auto-Hide
   Tool Tabs** in Preferences for that (it is off at first). The tabs start just
   under the view's header row. On a touch
   screen or pen tablet, tap the tool bar's edge to show the tabs for a few
   seconds. In **Collapsed** the strip is all of the tool bar: it always shows,
   floating over the view's left edge, and the view takes the full width.
4. **Tool Properties**: the active tool's settings. In **Open** they sit
   under the tools. In **Compact** they open as a popover when you pick a
   tool and stay until you drop the tool. Drag its title strip to move it
   and its bottom-right corner to resize it; it comes back where and how
   big you left it, even after a restart. Its circle drops the tool.
   **Collapsed** uses the same popover.

Stacked buttons (the ones with a small corner mark) work the same in every
mode: click to use the tool shown, hold the button or right-click it to
pick another one, which then shows on the button. Their list closes as
soon as the pointer leaves both the button and the list.

The thin, darker bar down the right edge of the tabs is the tool bar's
grip: it lightens under the pointer. Drag it to resize the tool bar in
**Open**, or to switch between **Open**, **Compact** and **Collapsed**.

## Common tasks

### Switch modes

Drag the right edge of the tab strip; the pointer turns into a resize
arrow over it. This edge is the tool bar's only handle: the line between
the tool bar and the view doesn't drag. In **Open** dragging the edge
sizes the tool bar; drag inward past its narrowest width and it snaps to
**Compact**, and further in to **Collapsed**. Drag outward to go back.
Each snap takes about the same travel, and one drag can go all the way
and turn back without letting go. On the way through, the drag holds in
**Compact** for a moment, so it's easy to stop there. **Layout > Tool
Bar** has the three modes too.

Switching keeps the tool you are using and the tab you are on. Each layout
remembers its own mode, and layouts saved before the modes existed open in
**Open**. To switch with a key, give **operandi.toolbox.mode** with
**open**, **compact** or **collapsed** a shortcut in the input map; the
command on its own steps to the next mode.

### Use a tool from the Collapsed tool bar

1. Point at a tab (or click it). Its tools open right beside that tab,
   centred on it, as a grid of icons, three to a row. A thin line
   separates the groups. A tool without an icon shows as an ordinary
   button with its name, across the whole pop-out. Hover a button for the
   tool's name and keys (the pop-out shows no keys on its buttons);
   **Shift** and **Ctrl** switch a button to its other versions, as in the
   other modes. The pop-out stays inside the view: it never covers the
   view's header row, and near the bottom it moves up so all of it shows.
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

**Preferences > Defaults > UI** has four settings for the tool bar:

| Setting | What it does | Default |
| --- | --- | --- |
| **Auto-Hide Tool Tabs** | The tabs show while the pointer is over the tool bar and hide again after it leaves. Off keeps them showing. | Off |
| **Tool Tab Hide Delay** | How long the tabs stay after the pointer leaves the tool bar. | 0.35 s |
| **Compact Tool Name Delay** | How soon a tool in the **Compact** tool bar shows its name. | 250 ms |
| **Button Stack Hold Time** | How long to hold a stacked button before its list opens. | 350 ms |

## Related

- [Interface](window.md)
- [Tool Properties](../panels/tool-properties.md)
