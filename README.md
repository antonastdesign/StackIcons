<div align="center">
  <img src="assets/app.ico" alt="Stack Icons Logo" width="84" height="84" />
  <h1>Stack Icons</h1>
  <p><strong>Cleanliness and order on your desktop.</strong></p>
  <p>A free, lightweight 64-bit stack and dock manager for Windows 10/11 built with Rust and styled in WinUI 3.</p>

  <p>
    <a href="https://github.com/antonastdesign/StackIcons/releases">
      <img src="assets/badges/download.svg" alt="Download v1.2.2" />
    </a>
    <img src="assets/badges/platform.svg" alt="Platform Win 10/11 (x64)" />
    <img src="assets/badges/rust.svg" alt="Built with Rust" />
  </p>
   <p>
    <a href="README.md">English</a> • <a href="README.ru.md">Русский</a> • <a href="README.by.md">Беларуская</a> • <a href="README.fr.md">Français</a>
  </p>
</div>

---

## ✨ About the Project

**Stack Icons** helps you eliminate desktop clutter by organizing shortcuts, folders, and files into clean, interactive stacks. Inspired by the classic *Standalone Stack 2*, this modern 64-bit rewrite fixes legacy `Program Files (x86)` path issues, removes stack limits, and brings native Windows 11 **WinUI 3** aesthetics.

## 🚀 Key Features

* **Two Display Modes:** Expand stacks in an elegant **Fan** arc or a structured **Grid** layout with a dynamic pointer tail (or let **Auto** mode choose based on item count).
* **Desktop Shortcuts or Unified Dock:** Keep individual stack shortcuts right on your desktop, or gather all stacks into a sleek desktop-level **Dock** panel with one click.
* **Zero Background Overhead:** When using desktop shortcuts, the app consumes **0 MB of RAM** at rest — it launches instantaneously on click and exits automatically once you pick an item.
* **Native 64-Bit Path Resolution:** Properly resolves `.lnk` shortcuts, executables, folders, and system icons without 32-bit redirection bugs.
* **WinUI 3 & System Themes:** Automatically adapts to Windows Light and Dark modes, supports High-DPI displays, and lets you customize stack icons.
* **100% Free:** No ads, no subscriptions, and no hidden telemetry.

## 📥 Installation

1. Go to the [**Releases**](https://github.com/antonastdesign/StackIcons/releases) page.
2. Download `StackIcons_Setup_1.2.3_x64.exe`.
3. Run the installer and choose your preferred installation mode (for the current user without admin rights, or system-wide for all users).
4. Launch **Stack Icons**, create your first stack, and place shortcuts on your desktop or enable the Dock!

## 🗺 Roadmap

* [x] **v1.0.x** — Core Fan & Grid layouts, WinUI 3 settings UI, desktop-level Dock, and multilingual installer.
* [x] **v1.1** — UI/UX polish, built-in interface localization (English, Russian, and community translations).
* [x] **v1.2** — Drag-and-drop folders/icons into settings, customizable icon sizes & opacity.


## 👥 Authors & License

* **Anton Astafurov** — concept, UI/UX design, and testing.
* **AI Assistant (Google)** — architecture and Rust implementation.

Distributed under a proprietary freeware license (**All Rights Reserved**). Free for personal, non-commercial use. Modification and redistribution of modified builds are prohibited. See [`LICENSE`](LICENSE) for full details.