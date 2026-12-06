---
version: 1.0.0
name: Siphon Design System
description: A high-precision, low-friction dark-mode interface designed for Siphon — a next-generation download manager. Built around obsidian surfaces, crisp 1px hairline borders, tabular telemetry readouts, and cobalt-to-ice directional accents that keep bandwidth metrics and active queues readable at a glance.

colors:
  primary: "#3b82f6"          # Cobalt Spark — active downloads, primary actions, progress bars
  primary-hover: "#2563eb"    # Deep Cobalt — pressed / active button states
  signal: "#38bdf8"           # Ice Glow — peak throughput spikes, active chunk segments, focus rings
  success: "#10b981"          # Verified Emerald — completed downloads, checksum/hash verified
  warning: "#f59e0b"          # Throttle Amber — speed-limited tasks, paused/queued warnings
  error: "#ef4444"            # Drop Crimson — failed connections, corrupted chunks, destructive actions
  canvas: "#0a0b0d"           # Deep Zinc — primary application background and window frame
  canvas-soft: "#101216"      # Recessed Obsidian — sidebar, secondary toolbars, inset panels
  surface: "#14161a"          # Translucent Mist — download item cards, elevated containers
  surface-raised: "#1c1f26"   # Slate Hover — hovered rows, active selections, modal surfaces
  surface-overlay: "#242832"  # Graphite — dropdown menus, tooltips, context popovers
  hairline: "#232730"         # Subtle Steel — 1px structural dividers and card borders
  hairline-strong: "#323744"  # Active Border — focused inputs and selected row outlines
  ink: "#f8fafc"              # Pure Frost — primary text, filenames, speed readouts
  ink-soft: "#94a3b8"         # Cool Slate — metadata, file sizes, secondary labels
  ink-muted: "#64748b"        # Dim Ash — timestamps, inactive icons, placeholder text
  on-primary: "#ffffff"       # White — text and icons on cobalt/error fills
  torrent-violet: "#8b5cf6"   # Swarm Violet — P2P / magnet / torrent protocol badge
  stream-cyan: "#06b6d4"      # Stream Cyan — HLS / m3u8 / video capture protocol badge

typography:
  display:
    fontFamily: Inter
    fontSize: 28px
    fontWeight: 700
    lineHeight: 1.15
    letterSpacing: -0.6px
  title:
    fontFamily: Inter
    fontSize: 16px
    fontWeight: 600
    lineHeight: 1.3
    letterSpacing: -0.3px
  nav-link:
    fontFamily: Inter
    fontSize: 13px
    fontWeight: 500
    lineHeight: 1.2
    letterSpacing: -0.1px
  ui-label:
    fontFamily: Inter
    fontSize: 11px
    fontWeight: 600
    lineHeight: 1.1
    letterSpacing: 0.4px
  body:
    fontFamily: Inter
    fontSize: 13px
    fontWeight: 400
    lineHeight: 1.45
    letterSpacing: -0.05px
  body-strong:
    fontFamily: Inter
    fontSize: 13px
    fontWeight: 600
    lineHeight: 1.4
    letterSpacing: -0.1px
  telemetry:
    fontFamily: Inter
    fontSize: 12px
    fontWeight: 600
    lineHeight: 1.2
    letterSpacing: 0px
    fontFeatureSettings: '"tnum" 1, "cv05" 1'
  micro:
    fontFamily: Inter
    fontSize: 11px
    fontWeight: 400
    lineHeight: 1.3
    letterSpacing: 0px

rounded:
  none: 0px
  xs: 4px
  sm: 6px
  md: 8px
  lg: 12px
  xl: 16px
  full: 9999px

spacing:
  xxs: 2px
  xs: 4px
  sm: 8px
  md: 12px
  lg: 16px
  xl: 24px
  xxl: 32px
  section: 48px

components:
  title-bar:
    backgroundColor: "{colors.canvas}"
    textColor: "{colors.ink-soft}"
    typography: "{typography.nav-link}"
    rounded: "{rounded.none}"
    padding: "{spacing.sm} {spacing.lg}"
    height: 38px
  toolbar:
    backgroundColor: "{colors.canvas-soft}"
    textColor: "{colors.ink}"
    typography: "{typography.nav-link}"
    rounded: "{rounded.none}"
    padding: "{spacing.sm} {spacing.lg}"
    height: 48px
  sidebar-nav:
    backgroundColor: "{colors.canvas-soft}"
    textColor: "{colors.ink-soft}"
    typography: "{typography.nav-link}"
    rounded: "{rounded.none}"
    padding: "{spacing.md}"
    width: 220px
  sidebar-item:
    backgroundColor: "transparent"
    textColor: "{colors.ink-soft}"
    typography: "{typography.nav-link}"
    rounded: "{rounded.sm}"
    padding: "{spacing.sm} {spacing.md}"
  sidebar-item-active:
    backgroundColor: "{colors.surface-raised}"
    textColor: "{colors.ink}"
    activeIndicator: "{colors.primary}"
    typography: "{typography.body-strong}"
    rounded: "{rounded.sm}"
    padding: "{spacing.sm} {spacing.md}"
  button-primary:
    backgroundColor: "{colors.primary}"
    textColor: "{colors.on-primary}"
    typography: "{typography.body-strong}"
    rounded: "{rounded.sm}"
    padding: "{spacing.sm} {spacing.lg}"
  button-primary-pressed:
    backgroundColor: "{colors.primary-hover}"
    textColor: "{colors.on-primary}"
    typography: "{typography.body-strong}"
    rounded: "{rounded.sm}"
    padding: "{spacing.sm} {spacing.lg}"
  button-secondary:
    backgroundColor: "{colors.surface}"
    textColor: "{colors.ink}"
    borderColor: "{colors.hairline}"
    typography: "{typography.nav-link}"
    rounded: "{rounded.sm}"
    padding: "{spacing.sm} {spacing.md}"
  button-ghost:
    backgroundColor: "transparent"
    textColor: "{colors.ink-soft}"
    typography: "{typography.nav-link}"
    rounded: "{rounded.sm}"
    padding: "{spacing.xs} {spacing.sm}"
  button-icon:
    backgroundColor: "{colors.surface}"
    textColor: "{colors.ink-soft}"
    borderColor: "{colors.hairline}"
    rounded: "{rounded.sm}"
    size: 30px
  url-input:
    backgroundColor: "{colors.canvas}"
    textColor: "{colors.ink}"
    borderColor: "{colors.hairline-strong}"
    typography: "{typography.body}"
    rounded: "{rounded.sm}"
    padding: "{spacing.sm} {spacing.md}"
    height: 36px
  search-field:
    backgroundColor: "{colors.surface}"
    textColor: "{colors.ink}"
    borderColor: "{colors.hairline}"
    typography: "{typography.body}"
    rounded: "{rounded.sm}"
    padding: "{spacing.xs} {spacing.md}"
    height: 32px
  download-row:
    backgroundColor: "{colors.surface}"
    textColor: "{colors.ink}"
    borderColor: "{colors.hairline}"
    typography: "{typography.body}"
    rounded: "{rounded.md}"
    padding: "{spacing.md} {spacing.lg}"
  download-row-selected:
    backgroundColor: "{colors.surface-raised}"
    textColor: "{colors.ink}"
    borderColor: "{colors.primary}"
    typography: "{typography.body}"
    rounded: "{rounded.md}"
    padding: "{spacing.md} {spacing.lg}"
  progress-bar-track:
    backgroundColor: "{colors.canvas}"
    rounded: "{rounded.full}"
    height: 6px
  progress-bar-fill:
    backgroundColor: "{colors.primary}"
    accentGlow: "{colors.signal}"
    rounded: "{rounded.full}"
    height: 6px
  chunk-segment-map:
    backgroundColor: "{colors.canvas}"
    activeSegment: "{colors.signal}"
    completedSegment: "{colors.primary}"
    borderColor: "{colors.hairline}"
    rounded: "{rounded.xs}"
    height: 10px
  protocol-badge:
    backgroundColor: "{colors.surface-raised}"
    textColor: "{colors.ink-soft}"
    typography: "{typography.ui-label}"
    rounded: "{rounded.xs}"
    padding: "{spacing.xxs} {spacing.xs}"
  telemetry-pill:
    backgroundColor: "{colors.canvas}"
    textColor: "{colors.signal}"
    borderColor: "{colors.hairline}"
    typography: "{typography.telemetry}"
    rounded: "{rounded.full}"
    padding: "{spacing.xs} {spacing.md}"
  inspector-drawer:
    backgroundColor: "{colors.canvas-soft}"
    textColor: "{colors.ink}"
    borderColor: "{colors.hairline}"
    typography: "{typography.body}"
    rounded: "{rounded.none}"
    padding: "{spacing.lg}"
  modal-card:
    backgroundColor: "{colors.surface}"
    textColor: "{colors.ink}"
    borderColor: "{colors.hairline-strong}"
    typography: "{typography.body}"
    rounded: "{rounded.lg}"
    padding: "{spacing.xl}"
  status-bar:
    backgroundColor: "{colors.canvas-soft}"
    textColor: "{colors.ink-soft}"
    borderColor: "{colors.hairline}"
    typography: "{typography.telemetry}"
    rounded: "{rounded.none}"
    padding: "{spacing.xs} {spacing.lg}"
    height: 28px
  toast-notification:
    backgroundColor: "{colors.surface-overlay}"
    textColor: "{colors.ink}"
    borderColor: "{colors.hairline-strong}"
    typography: "{typography.body}"
    rounded: "{rounded.md}"
    padding: "{spacing.md} {spacing.lg}"

---

## Overview

**Siphon** is designed as a **precision desktop utility** — silent, dense, and instant. Where legacy download managers rely on dated system grays, cluttered ribbons, and jarring primary icons, Siphon treats bandwidth management like a modern telemetry instrument. The interface sits on a deep `{colors.canvas}` obsidian base, dividing workspaces with crisp 1px `{colors.hairline}` borders rather than heavy drop shadows.

The visual hierarchy runs on a **restrained dark-neutral chassis with high-contrast cobalt telemetry**. Surfaces step subtly from `{colors.canvas}` (`#0a0b0d`) to `{colors.canvas-soft}` (`#101216`) and `{colors.surface}` (`#14161a`), keeping long download queues comfortable to scan for hours. Saturated color is strictly rationed for live state feedback: `{colors.primary}` Cobalt Spark marks active transfers and primary actions, `{colors.signal}` Ice Glow highlights peak throughput and active connection segments, and `{colors.success}` emerald confirms completed files and verified hashes.

**Key Characteristics:**
- **Obsidian layered surfaces** separated by crisp 1px `{colors.hairline}` borders instead of heavy shadows.
- **Single-family typography (`Inter`)** with strict tabular numerals (`tnum`) so rapidly changing speeds (`118.4 MB/s`), percentages, and ETAs never jitter horizontally.
- **Rationed directional color**: cobalt (`#3b82f6`) and ice cyan (`#38bdf8`) represent active data flow; neutral grays carry all structural chrome.
- **Multi-segment transparency**: visual chunk maps (`{components.chunk-segment-map}`) expose parallel connections without visual clutter.
- **Keyboard-first density**: compact toolbars, instant URL paste bar, and collapsible inspector drawers built for desktop speed.

---

## Colors

### Brand & Directional Flow
- **Cobalt Spark** (`{colors.primary}` — `#3b82f6`): The primary brand accent. Used for the `+ New Download` CTA, active progress fills, selected tabs, and primary toggles.
- **Deep Cobalt** (`{colors.primary-hover}` — `#2563eb`): Hover and active-press feedback for primary buttons.
- **Ice Glow** (`{colors.signal}` — `#38bdf8`): Live throughput highlights, active download chunks, bandwidth sparkline peaks, and keyboard focus rings.

### Surfaces & Borders
- **Deep Zinc** (`{colors.canvas}` — `#0a0b0d`): Main window backdrop, progress tracks, and inset input wells.
- **Recessed Obsidian** (`{colors.canvas-soft}` — `#101216`): Left navigation sidebar, top action toolbar, bottom telemetry status bar, and detail drawer.
- **Translucent Mist** (`{colors.surface}` — `#14161a`): Default download queue cards and modal containers.
- **Slate Hover** (`{colors.surface-raised}` — `#1c1f26`): Active sidebar item, hovered download row, and selected cards.
- **Graphite** (`{colors.surface-overlay}` — `#242832`): Context menus, dropdowns, and floating toast notifications.
- **Subtle Steel** (`{colors.hairline}` — `#232730`): Default 1px structural borders and row dividers.
- **Active Border** (`{colors.hairline-strong}` — `#323744`): Focused inputs, modal edges, and elevated control borders.

### Text & Semantic States
- **Pure Frost** (`{colors.ink}` — `#f8fafc`): File names, primary headings, and live speed metrics.
- **Cool Slate** (`{colors.ink-soft}` — `#94a3b8`): File sizes, host domains, secondary labels, and navigation links.
- **Dim Ash** (`{colors.ink-muted}` — `#64748b`): Queued/paused timestamps, disabled controls, and input placeholders.
- **Verified Emerald** (`{colors.success}` — `#10b981`): Completed transfers and SHA-256/MD5 checksum verification.
- **Throttle Amber** (`{colors.warning}` — `#f59e0b`): Bandwidth-capped tasks, retries, and paused states.
- **Drop Crimson** (`{colors.error}` — `#ef4444`): Broken links, HTTP/network errors, and delete actions.
- **Protocol Badges**: `{colors.torrent-violet}` (`#8b5cf6`) for P2P/Magnet links; `{colors.stream-cyan}` (`#06b6d4`) for HLS/m3u8 media streams.

---

## Typography

### Font Family
Siphon uses **Inter** across the entire application — from display headings down to dense telemetry tables. To eliminate horizontal number jitter during real-time speed updates, all numerical readouts enforce OpenType tabular figures (`font-variant-numeric: tabular-nums` / `font-feature-settings: "tnum" 1, "cv05" 1`).

### Hierarchy

| Token | Size | Weight | Line Height | Letter Spacing | Use |
|---|---|---|---|---|---|
| `{typography.display}` | 28px | 700 | 1.15 | -0.6px | Onboarding titles, empty-state headers, total speed hero metric |
| `{typography.title}` | 16px | 600 | 1.3 | -0.3px | Modal titles, inspector drawer file header |
| `{typography.body-strong}` | 13px | 600 | 1.4 | -0.1px | Download item filenames, active sidebar items, primary buttons |
| `{typography.nav-link}` | 13px | 500 | 1.2 | -0.1px | Sidebar categories, toolbar actions, secondary buttons |
| `{typography.body}` | 13px | 400 | 1.45 | -0.05px | URL inputs, descriptions, settings labels |
| `{typography.telemetry}` | 12px | 600 | 1.2 | 0px (`tnum`) | Speed (`MB/s`), progress `%`, ETA countdown, status bar totals |
| `{typography.ui-label}` | 11px | 600 | 1.1 | 0.4px | Uppercase section headers (`CATEGORIES`, `PROTOCOLS`), file type badges |
| `{typography.micro}` | 11px | 400 | 1.3 | 0px | Host domain, chunk index tooltips, timestamps |

---

## Layout & Elevation

### Application Shell
- **Top Toolbar (`48px`)**: Houses `+ Add URL` (`{components.button-primary}`), Pause All / Resume All controls, a quick-paste URL bar, and a search/filter input.
- **Left Sidebar (`220px`)**: Divided into **Status** (*All*, *Active*, *Queued*, *Completed*) and **Smart Categories** (*Archives*, *Media*, *Software*, *Torrents*, *Streams*), pinned above a compact real-time bandwidth sparkline widget.
- **Main Queue Canvas**: A scrollable list of `{components.download-row}` cards separated by `8px` (`{spacing.sm}`) vertical gaps, keeping high information density without visual crowding.
- **Bottom Status Bar (`28px`)**: Displays active thread count, global speed limiter toggle, total download speed (`↓ 112.4 MB/s`), and total upload speed (`↑ 4.2 MB/s`).

### Elevation & Depth
Siphon avoids heavy drop shadows in favor of **tonal luminance steps + 1px hairline borders**:
- **Level 0 (Recessed)**: `{colors.canvas}` (`#0a0b0d`) for progress tracks and text inputs.
- **Level 1 (Shell)**: `{colors.canvas-soft}` (`#101216`) for sidebar, toolbar, and status bar.
- **Level 2 (Cards)**: `{colors.surface}` (`#14161a`) with `1px solid {colors.hairline}` for download rows.
- **Level 3 (Floating)**: `{colors.surface-overlay}` (`#242832`) with `1px solid {colors.hairline-strong}` and subtle shadow (`0 12px 32px rgba(0, 0, 0, 0.55)`) reserved strictly for modals, dropdowns, and toasts.

---

## Do's and Don'ts

### Do
- Enforce `font-variant-numeric: tabular-nums` on every speed, size, percentage, and ETA readout.
- Keep `1px solid {colors.hairline}` borders crisp so cards remain distinct on low-contrast monitors.
- Use `{colors.signal}` (`#38bdf8`) exclusively to highlight active data movement (active chunks, live speed pills, progress tips).
- Support full keyboard navigation (`Ctrl/Cmd+V` anywhere to trigger Add URL, `Space` to pause/resume selected row, `Delete` to remove).

### Don't
- Don't mix other font families — keep `Inter` consistent across UI and telemetry using OpenType `tnum` and `cv05` features.
- Don't use bright gradients or glass blur on dense queue rows; reserve translucency only for floating overlays.
- Don't use saturated colors for static category icons — keep sidebar icons `{colors.ink-soft}` so active download progress bars naturally dominate the screen.