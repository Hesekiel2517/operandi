# Kit Manager and kit packages: GUI checklist

Branch `kit-manager`. Use a QA build (`scripts/bundle-dev.sh`) with its own
data folder (`OPERANDI_DEV_DATA`). Make packages with
`scripts/package-kit.sh examples/kits/off_import` (and the same for
`examples/kits/plasticity_link` and `examples/kits/octane_bridge`); they
land in `development/kits/` as `.opkit` files. For the Python kits, turn on
Python scripting (Preferences > Defaults > Application > Experimental).

## Installing a package

1. Finder: double-click `off_import-…opkit` (after `lsregister -f` on the QA app if Finder doesn't offer Operandi). Operandi comes forward with the **Install Kit** dialog: name and version, By, Licence, description, "Adds File > Import reads .off", "Reaches nothing outside its folder", the trust sentence. Buttons top to bottom: Install and Turn On (Ret), Cancel (Esc), Install Only (UIC-83/84).
2. Cancel: nothing in the Kits folder; status "Kit not installed".
3. Drop the same `.opkit` on the window: the same dialog. Install and Turn On: File > Import lists OFF files at once (no restart); `cube.off` imports.
4. System > Install Kit…: the file panel shows `.opkit`/`.zip`; pick the Plasticity package; the dialog lists commands, menu entries (Kits > Plasticity > …), panels (Plasticity Link), "connects to localhost:8980". Install Only: the kit is installed, off, no Kits menu.
5. Install the same package again: the dialog says "Replaces the installed …"; installing keeps the kit's on/off state.
6. Drop a broken package (rename any file to `x.opkit`): a notice says why ("neither a kit package…"); nothing installed. A package whose `api_version` is 9 says "needs kit API 9".
7. A dialog over another dialog: with the install dialog open, a second drop does nothing.

## Kit Manager

8. System > Kits… opens the Kit Manager window; Layout > Windows/Palettes lists and ticks it; the same entry closes it.
9. Each kit has a section titled name + version, an On switch, Version · Licence, Adds…, Reaches…, Folder, Show Folder, Remove…; OFF also has Reset Import Options.
10. Switch Plasticity Link On: the Turn On Kit question shows the summary and trust sentence; Turn On turns it on, Cancel leaves it off (the switch goes back).
11. With Python scripting off, an on Python kit shows "Problem: needs Python scripting…".
12. Switch a kit Off: its file types / Kits menu entries / panel go at once.
13. Remove… asks "Remove kit …? Its folder is deleted"; Remove deletes the folder, the kit leaves the list, its menu and panel go; Cancel keeps it.
14. Reset Import Options (once the import-options branch is in): the kit's Import dialog opens at the kit's defaults again. Before that, the status line says it had no options.
15. Quit, copy a kit folder into the Kits folder by hand, start: status line "1 new kit found — System > Kits…"; the Kit Manager shows it as New with Turn On…; it is off until you confirm.
16. Reload, Show Kits Folder and Show Folder do what they say; each button's line shows in the Command History.

## Kit menus and panels

17. With Plasticity Link on: a **Kits** menu sits before Help with Plasticity > Connect, Refresh, Push, separator, Live Link On/Off, separator, Disconnect, separator, Plasticity Panel. With Python off, kit command entries are greyed and their tooltip says why.
18. Kits > Plasticity > Plasticity Panel (or Layout > Windows/Palettes > Plasticity Link) opens the panel: Status: Not connected, Server, Only Visible, buttons Connect … Disconnect.
19. Start Plasticity's connection server, press Connect: the status line in the panel changes to "Connected to localhost:8980" without moving the mouse over it; Disconnect brings back "Not connected".
20. Octane Live Bridge on: Kits > Octane …, the Octane Live Bridge panel; Connect (Live On) changes the status to "Live link on, …"; with the Octane service not running it says so.
21. Turn both kits off: the Kits menu disappears; open kit panels close.
22. Light and dark themes: the dialog and the panels use the shared form look (UIC-94).
