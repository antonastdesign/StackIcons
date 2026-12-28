All significant changes to the Stack Icons project, from the very first release to the current version, are documented in this file.

[v1.2.3] — 2026-12-28

### Added

- **Keyboard Navigation in Stacks:** Navigate through stack items using arrow keys (`Up`, `Down`, `Left`, `Right`) in both **Grid** and **Fan** display modes, and launch the selected shortcut with `Enter`.
- **WinUI 3 Style Search Box:** Typing in **Grid** mode now brings up a sleek WinUI 3 search input with an accent focus indicator, vector search icon, and a quick-clear (`×`) button. Pressing `Esc` clears the active query first, and closes the flyout on a second press.
- **French Localization (`Français`):** Added full French UI translation with automatic detection of `fr-*` Windows system locales.
- **Serbian (Latin) Installer Support:** Added **Serbian (Latin)** language selection and localized EULA to the Windows setup wizard.

### Changed & Fixed

- Fixed text wrapping for long titles and subtitles across localized UIs in settings cards.
- Aligned card widths and layout spacing in the stack editor.
- General code cleanup and optimizations via `cargo clippy`.

[v1.2.2] — 22.12.2026

Added
• Belarusian interface language (Беларуская): full localization of the application, with automatic detection of the Belarusian Windows locale when the system language is selected.
• System context menu for shortcuts in Grid and Fan views: right-clicking any item within an expanded stack now opens the native Windows context menu (e.g., "Run as administrator," "Open file location," "Properties," etc.).
• Desktop shortcut backup (Desktop Backup): backups of all stack shortcuts are now automatically saved in the root data directory (Documents\Stack Icons\Desktop Backup). A "Backup" card has been added to the "Settings" section, allowing you to save copies of existing stacks with a single click.

Improvements and Fixes
• Instant shortcut updates without duplicates: when a stack is renamed or deleted, the corresponding shortcut on the desktop and in the backup folder is updated immediately, with a forced refresh of Windows Explorer (no need to press F5).
• Refreshed Grid view appearance: the triangular pointer ("tail") on the Grid pop-up panel has been removed for a cleaner, WinUI 3-style look.

[v1.2.1] — 21.12.2026

Added

• Windows Update-style version checking: a card for checking new versions has been added to the bottom of the "Settings" section, which also displays the date and time of the last check. The application does not access the network in the background; it checks for updates only when the button is clicked (via GitVerse for the Russian language, and via GitHub for all other languages).
Windows 10/11 automatic accent color: buttons, toggles, the selected stack indicator, and UI accents now automatically pull the system accent color from the registry (HKCU\Software\Microsoft\Windows\DWM\AccentColor), with intelligent text contrast calculation for both light and dark themes.
Fixed

Settings page scrolling: the update check card has been integrated into the main scrollable area, ensuring the entire "Settings" page scrolls smoothly, even when the "About" section is expanded.
[v1.2.0] — 20.12.2026

Added

Drag-and-drop stack sorting: you can now reorder stacks by dragging items in the left-hand panel of the stack manager; the Dock panel automatically reflects the new order.
Stack name in "Grid" mode: when a stack is expanded in grid view, a header displaying the group name appears at the top of the window (this can be toggled via the "Show stack name in grid" setting).
Labels under icons in the horizontal Dock: an option to "Show labels under icons (in horizontal Dock)" has been added, displaying compact, single-line labels (truncated with an ellipsis) beneath each stack and the Recycle Bin when the Dock is positioned at the top or bottom of the screen.
Instant window title update upon language change: the system window title is translated immediately when a new language is selected in the settings. Improved

Crisp Windows 11 Recycle Bin icon and detached context menu: The system Recycle Bin icon is now extracted in high resolution (48×48, from `imageres.dll`). The context menu for the Dock and the Recycle Bin has been moved to a separate, rounded WinUI 3 window; it is no longer clipped by the height of the Dock panel and can be closed by clicking anywhere in the empty space outside of it.
[v1.1.0] — 20.12.2026

Added

Language support (Russian and English): You can now switch the interface language in real-time via "Settings → Appearance & Behavior" (options include: Default (system-matched), Russian, and English). The app automatically detects your Windows language upon the first launch.
Multilingual installer: The Inno Setup-based installer automatically detects your Windows language and runs in either Russian or English.
Step-by-step quick-start guide: If no stacks have been created yet, an intuitive 8-step guide—designed in the WinUI 3 style—is displayed on the main screen.
Improved

Seamless updates over previous versions: The installer now correctly terminates the Dock’s background process before replacing files and automatically restores the Dock to your desktop once the installation is complete (if it was previously active).
[v1.0.5] — 19.12.2026

Added

Integration of the system Recycle Bin into the Dock: You can now add the Windows Recycle Bin to the Dock’s Acrylic panel. It features automatic icon updates (empty/full states) and quick actions (Open Recycle Bin, Empty Recycle Bin). Dock position and offset settings: added the ability to choose the screen edge (Bottom, Top, Left, Right) and set an offset from the edge (0–24 px).
Portable mode: if a `portable.txt` file is present next to the `.exe`, the configuration and custom icons are saved within the program's folder.
Fixed

Executable version metadata: configured resource generation via `build.rs` and `winres` so that the correct version number—rather than `0.0.0.0`—is displayed in the `.exe` file properties within Windows Explorer.
[v1.0.4] — 18.12.2026

Added

Floating Acrylic Dock mode: added an "Acrylic"-style quick-launch panel ("Gather all stacks into the Dock"), consolidates all desktop stacks into a compact panel and restores the shortcuts to the desktop when disabled.
Desktop icon position preservation: remembers and restores the exact (X, Y) coordinates of shortcuts on the desktop when the Dock is enabled or disabled.
[v1.0.3] — 17.12.2026

Added

Custom icon selection for stacks: includes the standard Windows icon selection dialog (PickIconDlg) and supports custom .ico, .png, .exe, and .dll icon files located in the "Documents\Stack Icons\Icons" folder.
"Open Folder" button: adds an option to quickly navigate to the stack's source directory in Windows Explorer directly from the expanded menu.
[v1.0.2] — 16.12.2026

Added

Instant keyboard search: when a "Fan" or "Grid" view is open, you can start typing a name to instantly filter the items; press Enter to launch the first match, or Backspace/Esc to clear the search and close the view.
Column count configuration and "Auto" mode: allows you to set the number of columns (3–10) for the grid view, with an automatic toggle between "Fan" mode (for up to 7 items) and "Grid" mode (for 8 or more items). [v1.0.1] — 15.12.2026

Fixed

Native 64-bit handling of shortcuts and paths: resolved issues with redirection to "Program Files (x86)" and fixed icon extraction via IShellLinkW on 64-bit Windows 10 and Windows 11.
Multi-monitor and high-DPI positioning: improved logic to ensure pop-up menus remain within the screen's workspace boundaries when using scaling between 100% and 200%.
[v1.0.0] — 14.12.2026

Added

Initial public release: a modern 64-bit successor to the "Standalone Stack 2" utility, written in Rust with a Windows 11 / WinUI 3 aesthetic. Features include support for Mica/Acrylic effects, light and dark themes, folder expansion in "Fan" or "Grid" layouts, and the ability to generate .lnk shortcuts for the desktop.