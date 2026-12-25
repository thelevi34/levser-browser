<p align="center"><img src="assets/icon.png" width="128" alt="Levser Browser logo"></p>

<h1 align="center">Levser Browser</h1>

<p align="center"><b>An ultra-fast, low-RAM Windows 10/11 web browser written in Rust — powered by Brave's <code>adblock-rust</code> and full Chrome Web Store extensions support.</b></p>

<p align="center">
  <img src="screenshot/home-en.png" width="88%" alt="Levser Browser New Tab Page">
</p>

## Highlights

- **Native Rust UI (`Levser.exe`)** — Window, tabs, menus, settings, bookmarks, downloads, and start page are rendered natively in Rust with Win32 + GDI+ (no Electron or Chromium UI bloat).
- **Brave `adblock-rust` Engine (`adblock 0.14`)** — Built-in Adblock Plus / EasyList / EasyPrivacy / Peter Lowe filter engine (`3,749` built-in rules + custom `.txt` filter lists in `%LOCALAPPDATA%\Levser\adblock\` + binary `.dat` snapshot cache + site-specific cosmetic CSS hiding).
- **Ultra-Low RAM Tuning** —
  - Lazy WebView2 startup (`0 MB` web engine until you open a website).
  - Capped renderer processes (`--renderer-process-limit=6`), `--process-per-site`, tighter MSE buffers (`40 MB` video / `4 MB` audio), tighter BackForwardCache (`1` page / `60s`), and disabled Chromium background telemetry/bloat.
  - Aggressive default tab sleeping (`20s`), auto-discarding idle tabs (`10 min`), `500 MB` default RAM ceiling, and real Windows `EmptyWorkingSet` trimming on minimize, douse, and ceiling overflow.
- **Google Chrome Extensions (CRX3)** — Install directly from the Chrome Web Store, from a `.crx` file, or from an unpacked developer folder (Manifest V2/V3, popups, options, toolbar pinning, and userscript manager bridge).
- **Live Search Autocomplete** — Instant local bookmark/history + live web search suggestions (Google, Brave, DuckDuckGo, Bing, Ecosia) with zero leakage in Private/Ghost tabs.
- **First-Run Intro & Live Rust Telemetry** — Guided welcome onboarding showcasing real live memory usage, language selection, themes, search engine, and privacy defaults, plus a quiet live `Native Rust · RAM` pill right inside the browser.
- **Classic Windows Setup Wizard (`LevserBrowserSetup.exe`)** — Standard multi-step Windows application installer (`Welcome -> License -> Destination with Browse… -> Installing -> Finish`, `4.6 MB` fully offline, no admin required, registers in Windows Installed Apps & Default Browsers, includes `Uninstall.exe`).
- **Privacy & Extras** — Encrypted DNS (DoH), self-closing Ghost private tabs, 12 color themes (dark & light mode), 6 languages including **English** (default) and **Arabic (`العربية`, full RTL)**, download manager, page translation, Reader Mode, and Picture-in-Picture.

## Screenshots

| First-Run Intro | Live Search Autocomplete |
| :---: | :---: |
| ![First-Run Intro](screenshot/intro.png) | ![Live Search Autocomplete](screenshot/search-suggest.png) |

| Classic Windows Setup Wizard | Settings & Arabic RTL |
| :---: | :---: |
| ![Windows Setup Wizard](screenshot/setup-welcome.png) | ![Arabic RTL New Tab](screenshot/home-ar.png) |

---

## Levser vs Brave vs Google Chrome (Real Benchmark)

Measured side-by-side on the **same machine** with isolated clean profiles (`LEVSER_DATA=<temp>` for Levser, `--user-data-dir=<temp>` for Brave and Chrome), counting **every process in the entire process tree** (including all Chromium / WebView2 GPU, network, and renderer child processes):

> **Test Environment:** Windows 11 Home (Build 26300) · AMD Ryzen 5 5600 (6-Core) · 16 GB RAM  
> **Versions Tested:** **Levser Browser v1.0.0** vs **Brave v159.1.101.68** vs **Google Chrome v159.0.8154.113**  
> **Test Page:** `https://en.wikipedia.org/wiki/Rust_(programming_language)`

### Performance & Memory Benchmark

| Metric | **Levser Browser v1.0.0** | **Brave v159.1.101.68** | **Chrome v159.0.8154.113** | Levser Advantage |
| :--- | :---: | :---: | :---: | :--- |
| **App Disk Footprint** | **3.98 MB** *(reuses Windows WebView2\*)* | **1,113.4 MB** (`1.11 GB`) | **535.1 MB** | **134× – 278× smaller** app binary |
| **Offline Installer Size** | **4.60 MB** (`LevserBrowserSetup.exe`) | ~1.5 MB online stub *(~120+ MB DL)* | ~1.5 MB online stub *(~110+ MB DL)* | Fully offline `4.6 MB` wizard |
| **Cold Launch to Window Visible** | **68 – 104 ms** *(avg ~82 ms)* | **276 – 474 ms** *(avg ~344 ms)* | **246 – 529 ms** *(avg ~352 ms)* | **~4.2× – 4.3× faster** startup |
| **New Tab Page — Processes** | **1 process** *(Native Rust Win32)* | **7 processes** | **14 processes** | **−86%** vs Brave · **−93%** vs Chrome |
| **New Tab Page — Private RAM** | **7.7 – 7.9 MB** | **344.5 – 344.8 MB** | **426.2 – 426.8 MB** | **−97.7%** vs Brave · **−98.2%** vs Chrome |
| **New Tab Page — Working Set** | **29.1 – 29.4 MB** | **473.9 – 612.7 MB** | **793.9 – 796.4 MB** | **−94.6%** vs Brave · **−96.3%** vs Chrome |
| **1 Web Tab (Wikipedia) — Processes** | **7 processes** *(incl. WebView2)* | **7 processes** | **13 processes** | **−46%** fewer processes vs Chrome |
| **1 Web Tab (Wikipedia) — Private RAM** | **238.1 MB** | **300.9 MB** | **447.7 MB** | **−20.9%** vs Brave · **−46.8%** vs Chrome |
| **1 Web Tab (Wikipedia) — Working Set** | **432.1 MB** | **519.0 MB** | **779.6 MB** | **−16.7%** vs Brave · **−44.6%** vs Chrome |

*\*Transparency note: Levser achieves its tiny `~4 MB` footprint by rendering the entire browser shell natively in Rust (Win32/GDI+) and reusing Microsoft's pre-installed Windows WebView2 Runtime for web rendering instead of bundling a separate `535 MB – 1.1 GB` Chromium copy. When a web page is opened, WebView2 processes are fully included in the memory measurements above.*

### Feature Comparison

| Feature | **Levser Browser** | **Brave Browser** | **Google Chrome** |
| :--- | :---: | :---: | :---: |
| **UI & Shell Language** | **100% Native Rust (Win32 + GDI+)** | C++ Chromium Views | C++ Chromium Views |
| **Built-in Ad & Tracker Blocker** | **Brave `adblock-rust` (`0.14`)** + custom `.txt` | **Brave `adblock-rust`** (full lists) | None (requires extension; MV3 limits) |
| **Chrome Web Store Extensions** | Supported (CRX3, `.crx`, unpacked) | Full native Chromium API | Full native Chromium API |
| **Lazy Web Engine on Startup** | **Yes** (`0 MB` web engine on Home) | No | No |
| **Auto Tab Sleep & RAM Ceiling** | **Yes** (`20s` sleep, `10m` unload, `500 MB` limit, `EmptyWorkingSet`) | Memory Saver | Memory Saver |
| **One-Click Douse All Tabs** | **Yes** (`Ctrl+Shift+D`) | No | No |
| **Self-Closing Ghost Tabs** | **Yes** (`Ctrl+Shift+E`, timer) | No (Private / Tor) | No (Incognito) |
| **Zero Telemetry / Crypto / AI Bloat** | **Clean & Zero Bloat** | Wallet, Leo AI, Rewards, News | Google telemetry & Gemini integration |
| **Platforms** | Windows 10 / 11 | Win, macOS, Linux, iOS, Android | Win, macOS, Linux, iOS, Android |

### Honest Summary

- **Where Levser wins:** Instant `~82 ms` startup, `~7.8 MB` idle memory on the start page (vs `~345 MB` in Brave and `~426 MB` in Chrome), **`46.8%` less RAM than Chrome** and **`20.9%` less RAM than Brave** even on an active web page, aggressive automatic tab sleeping & RAM trimming, `4.6 MB` offline installer, built-in `adblock-rust`, and zero telemetry/crypto/AI bloat.
- **Where Brave wins:** Cross-platform support, built-in Tor windows, out-of-the-box regional adblock lists (`80,000+` rules vs Levser's `3,749` built-in + user `.txt` lists), and Brave Sync across devices.
- **Where Chrome wins:** Cross-platform support, deepest Google ecosystem sync (passwords, payment methods, Passkeys), and 100% compatibility with every Chrome extension API edge-case.

---

## Build from Source (Windows)

Requirements: Rust (`x86_64-pc-windows-msvc`), Windows 10/11, and Microsoft WebView2 Runtime (built into Windows 11).

```powershell
# Run all tests (including Brave adblock-rust, search suggestions & dictionary tests)
cargo test -p levser

# Build Levser.exe, LevserBrowserSetup.exe, and Levser-Portable.zip into dist\
.\build.ps1 -Test
```

## Custom Adblock Filter Lists

Drop any Adblock Plus / EasyList / EasyPrivacy `.txt` filter file into:
`%LOCALAPPDATA%\Levser\adblock\` (or `data\adblock\` in Portable mode). Levser automatically compiles and caches a fast `engine.dat` binary snapshot on next launch.

## Credits & License

Licensed under the [MIT License](LICENSE). Built in Rust on top of the open-source [Madify](https://github.com/madriztra/Madify-Source) browser foundation (MIT) and Brave's [`adblock-rust`](https://github.com/brave/adblock-rust) engine (MPL-2.0).
