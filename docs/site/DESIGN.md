---
version: 1.0.0
name: Siphon Site Design System
description: "A synthesized marketing system for Siphon's single-page product and engineering landing page. Linear supplies the near-black canvas, four-step surface ladder and hairline discipline; Framer supplies the oversized poster display type, gradient atmosphere cards and pill CTA energy; Raycast supplies the product-as-hero rhythm and keycap vocabulary; x.ai supplies the uppercase tracked mono eyebrow; Siphon's own DESIGN.md supplies the cobalt and ice palette and the telemetry-first voice. The result is a dark, precise, motion-led page that reads like a download engine running in public."

colors:
  primary: "#3b82f6"
  primary-hover: "#2563eb"
  primary-soft: "rgba(59, 130, 246, 0.14)"
  signal: "#38bdf8"
  signal-soft: "rgba(56, 189, 248, 0.12)"
  success: "#10b981"
  warning: "#f59e0b"
  error: "#ef4444"
  torrent: "#8b5cf6"
  stream: "#06b6d4"
  ink: "#f8fafc"
  ink-soft: "#94a3b8"
  ink-muted: "#64748b"
  on-primary: "#ffffff"
  canvas: "#0a0b0d"
  canvas-deep: "#050608"
  canvas-soft: "#101216"
  surface: "#14161a"
  surface-raised: "#1c1f26"
  surface-overlay: "#242832"
  hairline: "#232730"
  hairline-strong: "#323744"
  gradient-hero-start: "#3b82f6"
  gradient-hero-mid: "#38bdf8"
  gradient-hero-end: "#8b5cf6"
  gradient-spotlight: "rgba(59, 130, 246, 0.22)"
  glow-signal: "rgba(56, 189, 248, 0.16)"
  shadow-float: "rgba(0, 0, 0, 0.55)"

typography:
  display-xxl:
    fontFamily: Inter Variable
    fontSize: 88px
    fontWeight: 600
    lineHeight: 0.95
    letterSpacing: -4.0px
    fontFeatureSettings: '"cv05" 1, "ss03" 1'
  display-xl:
    fontFamily: Inter Variable
    fontSize: 64px
    fontWeight: 600
    lineHeight: 1.0
    letterSpacing: -2.6px
    fontFeatureSettings: '"cv05" 1, "ss03" 1'
  display-lg:
    fontFamily: Inter Variable
    fontSize: 48px
    fontWeight: 600
    lineHeight: 1.05
    letterSpacing: -1.6px
  display-md:
    fontFamily: Inter Variable
    fontSize: 32px
    fontWeight: 600
    lineHeight: 1.12
    letterSpacing: -0.8px
  headline:
    fontFamily: Inter Variable
    fontSize: 24px
    fontWeight: 600
    lineHeight: 1.2
    letterSpacing: -0.4px
  subhead:
    fontFamily: Inter Variable
    fontSize: 20px
    fontWeight: 400
    lineHeight: 1.4
    letterSpacing: -0.2px
  body-lg:
    fontFamily: Inter Variable
    fontSize: 18px
    fontWeight: 400
    lineHeight: 1.55
    letterSpacing: -0.1px
  body:
    fontFamily: Inter Variable
    fontSize: 16px
    fontWeight: 400
    lineHeight: 1.6
    letterSpacing: 0
  body-sm:
    fontFamily: Inter Variable
    fontSize: 14px
    fontWeight: 400
    lineHeight: 1.55
    letterSpacing: 0
  caption:
    fontFamily: Inter Variable
    fontSize: 13px
    fontWeight: 500
    lineHeight: 1.4
    letterSpacing: 0.1px
  eyebrow:
    fontFamily: JetBrains Mono
    fontSize: 12px
    fontWeight: 600
    lineHeight: 1.2
    letterSpacing: 1.2px
    textTransform: uppercase
  mono:
    fontFamily: JetBrains Mono
    fontSize: 13px
    fontWeight: 400
    lineHeight: 1.6
    letterSpacing: 0
  mono-sm:
    fontFamily: JetBrains Mono
    fontSize: 11px
    fontWeight: 500
    lineHeight: 1.4
    letterSpacing: 0.8px
  button:
    fontFamily: Inter Variable
    fontSize: 14px
    fontWeight: 600
    lineHeight: 1.0
    letterSpacing: 0
  stat:
    fontFamily: Inter Variable
    fontSize: 56px
    fontWeight: 600
    lineHeight: 1.0
    letterSpacing: -2.0px
    fontFeatureSettings: '"tnum" 1, "cv05" 1'

rounded:
  xs: 4px
  sm: 6px
  md: 8px
  lg: 12px
  xl: 16px
  xxl: 24px
  pill: 9999px
  full: 9999px

spacing:
  xxs: 2px
  xs: 4px
  sm: 8px
  md: 12px
  lg: 16px
  xl: 24px
  xxl: 32px
  3xl: 48px
  section: 96px
  hero: 128px

components:
  nav-bar:
    backgroundColor: "{colors.canvas}"
    textColor: "{colors.ink-soft}"
    typography: "{typography.body-sm}"
    borderColor: "{colors.hairline}"
    height: 56px
    padding: "{spacing.sm} {spacing.xl}"
  nav-link:
    textColor: "{colors.ink-soft}"
    typography: "{typography.body-sm}"
  button-primary:
    backgroundColor: "{colors.primary}"
    textColor: "{colors.on-primary}"
    typography: "{typography.button}"
    rounded: "{rounded.md}"
    padding: "10px {spacing.lg}"
  button-primary-hover:
    backgroundColor: "{colors.primary-hover}"
    textColor: "{colors.on-primary}"
    rounded: "{rounded.md}"
  button-download:
    backgroundColor: "{colors.primary}"
    textColor: "{colors.on-primary}"
    typography: "{typography.button}"
    rounded: "{rounded.md}"
    padding: "12px {spacing.xl}"
    height: 44px
  button-secondary:
    backgroundColor: "{colors.surface}"
    textColor: "{colors.ink}"
    borderColor: "{colors.hairline}"
    typography: "{typography.button}"
    rounded: "{rounded.md}"
    padding: "10px {spacing.lg}"
  button-ghost:
    backgroundColor: transparent
    textColor: "{colors.ink-soft}"
    typography: "{typography.button}"
    rounded: "{rounded.md}"
    padding: "{spacing.sm} {spacing.md}"
  badge-protocol:
    backgroundColor: "{colors.surface-raised}"
    textColor: "{colors.ink-soft}"
    typography: "{typography.mono-sm}"
    rounded: "{rounded.xs}"
    padding: "{spacing.xxs} {spacing.xs}"
  badge-status:
    backgroundColor: "{colors.primary-soft}"
    textColor: "{colors.signal}"
    typography: "{typography.mono-sm}"
    rounded: "{rounded.xs}"
    padding: "{spacing.xxs} {spacing.xs}"
  eyebrow:
    textColor: "{colors.ink-muted}"
    typography: "{typography.eyebrow}"
  feature-card:
    backgroundColor: "{colors.surface}"
    textColor: "{colors.ink}"
    borderColor: "{colors.hairline}"
    typography: "{typography.body}"
    rounded: "{rounded.xl}"
    padding: "{spacing.xl}"
  gradient-spotlight-card:
    backgroundColor: "{colors.surface}"
    textColor: "{colors.ink}"
    borderColor: "{colors.hairline}"
    typography: "{typography.body}"
    rounded: "{rounded.xxl}"
    padding: "{spacing.xxl}"
  stat-block:
    backgroundColor: transparent
    textColor: "{colors.ink}"
    typography: "{typography.stat}"
  terminal-window:
    backgroundColor: "{colors.canvas-deep}"
    textColor: "{colors.ink-soft}"
    borderColor: "{colors.hairline}"
    typography: "{typography.mono}"
    rounded: "{rounded.lg}"
    padding: "{spacing.lg}"
  keycap:
    backgroundColor: "{colors.surface-raised}"
    textColor: "{colors.ink-soft}"
    borderColor: "{colors.hairline-strong}"
    typography: "{typography.mono-sm}"
    rounded: "{rounded.xs}"
    minWidth: 20px
    height: 20px
  chunk-segment-map:
    backgroundColor: "{colors.canvas}"
    completedSegment: "{colors.primary}"
    activeSegment: "{colors.signal}"
    pendingSegment: "{colors.hairline-strong}"
    borderColor: "{colors.hairline}"
    rounded: "{rounded.xs}"
    height: 10px
  progress-track:
    backgroundColor: "{colors.canvas}"
    rounded: "{rounded.full}"
    height: 6px
  footer:
    backgroundColor: "{colors.canvas}"
    textColor: "{colors.ink-muted}"
    borderColor: "{colors.hairline}"
    typography: "{typography.caption}"
    padding: "{spacing.3xl} {spacing.xl}"

motion:
  duration-instant: 100ms
  duration-fast: 200ms
  duration-base: 400ms
  duration-slow: 700ms
  duration-cinematic: 1200ms
  ease-out-expo: "cubic-bezier(0.16, 1, 0.3, 1)"
  ease-in-out: "cubic-bezier(0.65, 0, 0.35, 1)"
  ease-spring: "cubic-bezier(0.34, 1.56, 0.64, 1)"
  stagger-step: 60ms
  reveal-distance: 16px
  magnetic-max: 6px
---

## Overview

This is the marketing system for Siphon's single-page product and engineering landing page: one route, one conversion goal, no documentation portal. It is a **dark telemetry console turned into a poster**. The canvas is near-black, the structure is 1px hairlines, and color is rationed: cobalt is the brand and the primary action, ice is live data, violet and cyan only appear as protocol or gradient notes.

Three references are fused rather than averaged:

- **Linear** for the skeleton: `{colors.canvas}` near-black, a four-step surface ladder, hairline borders instead of shadows, display type with aggressive negative tracking, and a page whose protagonist is the product itself.
- **Framer** for the poster energy: oversized display statements, a pill-shaped secondary vocabulary, and one or two **gradient atmosphere cards** per page, never gradient section grounds.
- **Raycast** for the product-as-hero rhythm: the hero contains a working mock of the Siphon window, keycap glyphs teach shortcuts, and section rhythm is a generous 96px.

**Key Characteristics:**

- Dark-only. There is no light mode and none is planned.
- One chromatic accent per viewport: cobalt `{colors.primary}` for action, ice `{colors.signal}` for live data.
- Hairline depth. No drop shadows on the page except the floating product mockup (`{colors.shadow-float}`).
- Display type at weight 600 with negative tracking; body at 400; eyebrows in tracked uppercase mono.
- Telemetry typography: every speed, size, percentage and ETA uses tabular numerals (`tnum`) and the `cv05` alternate.
- Motion is data-flow: things fill, travel, split and complete. Nothing spins decoratively.
- The product mockup is the hero image. No stock photography, no 3D blobs, no emoji.

## Colors

### Brand and Accent

- **Cobalt** (`{colors.primary}`): primary CTA, brand mark, focus ring, active nav indicator.
- **Deep Cobalt** (`{colors.primary-hover}`): hover and pressed CTA.
- **Cobalt Soft** (`{colors.primary-soft}`): badge and state fills at 14% alpha.
- **Ice** (`{colors.signal}`): live throughput, active chunk segments, the bandwidth sparkline, focus rings.
- **Torrent Violet** (`{colors.torrent}`): BitTorrent protocol badge and the violet stop of the hero gradient.
- **Stream Cyan** (`{colors.stream}`): stream capture protocol badge.

### Surfaces

- **Canvas** (`{colors.canvas}`): default page background.
- **Canvas Deep** (`{colors.canvas-deep}`): terminal window and full-bleed hero base.
- **Canvas Soft** (`{colors.canvas-soft}`): nav, footer, inset panels.
- **Surface** (`{colors.surface}`): cards.
- **Surface Raised** (`{colors.surface-raised}`): hovered cards, keycaps, badges.
- **Surface Overlay** (`{colors.surface-overlay}`): menus and tooltips only.
- **Hairline** (`{colors.hairline}`): every border and divider.
- **Hairline Strong** (`{colors.hairline-strong}`): focused inputs and keycap edges.

### Text

- **Ink** (`{colors.ink}`): headlines and primary copy.
- **Ink Soft** (`{colors.ink-soft}`): body, nav, metadata.
- **Ink Muted** (`{colors.ink-muted}`): eyebrows, footer, captions.

### Signature Gradient

The hero atmosphere is a single radial/linear blend from `{colors.gradient-hero-start}` through `{colors.gradient-hero-mid}` to `{colors.gradient-hero-end}` at low opacity over `{colors.canvas-deep}`. It is a card or hero backdrop, never a full section fill. One gradient moment per viewport.

## Typography

### Font Family

- **Inter Variable** for everything textual. Enable `cv05` (single-storey g) and `ss03`; enable `tnum` on all numeric readouts through the `.telemetry` utility.
- **JetBrains Mono** for eyebrows, code, protocol badges and keycaps. It is the "instrument label" voice.

### Principles

- Letter-spacing scales with size: -4px at 88px, -2.6px at 64px, 0 at body.
- Weight stays inside 400-600. No 800/900.
- Eyebrows are uppercase mono with positive tracking (+1.2px) to contrast with the negative-tracked display.
- Numbers are always tabular.

## Layout

- **Container:** 1200px max width, 24px gutters (32px above 1440px).
- **Section rhythm:** `{spacing.section}` 96px between sections; `{spacing.hero}` 128px top padding on the hero.
- **Grids:** 3-up feature grid at desktop, 2-up at 1024px, 1-up at 768px.
- **Whitespace philosophy:** the dark canvas is the whitespace. Sections separate by surface lift and hairlines, not by color blocks.

### Page Sequence (single page)

1. **Nav** (56px, sticky): Siphon mark left, links (Features, Architecture, Roadmap, GitHub), OS-aware Download CTA right.
2. **Hero:** eyebrow (`OPEN-SOURCE DOWNLOAD ENGINE`), display-xxl headline, subhead, Download CTA + secondary "View source", and the product mockup with an animated chunk map and bandwidth readout.
3. **Capability strip:** four hairline cells (multi-connection, resume, URL refresh, SHA-256).
4. **Engine deep-dive:** alternating text/mock rows. Work-stealing diagram, expired URL before/after, hash verification.
5. **Performance band:** oversized stats (`~10 MB`, `Rust + Tauri 2`, `60 fps`) with count-up.
6. **Protocols:** HTTP/HTTPS, BitTorrent/Magnet, Streams, each with a badge and one line.
7. **Architecture & Quick Start:** layer diagram plus a terminal window with `cargo test --workspace`, `npm test`, `npm run tauri dev`; links to GitHub docs, roadmap and source.
8. **Closing CTA:** gradient card with the Download button.
9. **Footer:** license, GitHub, releases.

## Elevation & Depth

| Level | Treatment | Use |
|---|---|---|
| 0 (flat) | No border, no shadow | Canvas-mounted display type, footer |
| 1 (hairline) | 1px `{colors.hairline}` on `{colors.surface}` | Feature cards, terminal |
| 2 (lift) | `{colors.surface-raised}` + 1px `{colors.hairline-strong}` | Hovered cards, keycaps |
| 3 (floating) | `{colors.surface-overlay}` + 0 12px 32px `{colors.shadow-float}` | Only the hero product mockup and menus |

Depth is carried by the surface ladder and hairlines. Saturation substitutes for shadow only inside the gradient card.

## Shapes

| Token | Value | Use |
|---|---|---|
| `{rounded.xs}` | 4px | Badges, keycaps, chunk segments |
| `{rounded.sm}` | 6px | Inline tags, small buttons |
| `{rounded.md}` | 8px | Buttons, inputs |
| `{rounded.lg}` | 12px | Terminal, small panels |
| `{rounded.xl}` | 16px | Feature cards |
| `{rounded.xxl}` | 24px | Gradient atmosphere card |
| `{rounded.pill}` | 9999px | Filter chips, status pills |

## Components

### Navigation

**`nav-bar`** - sticky, `{colors.canvas}` with a 1px bottom hairline, 56px tall. Left: wordmark. Center: `nav-link` items. Right: `button-primary` with an OS-detected label ("Download for Windows" / "Download for Linux").

### Buttons

**`button-primary`** - cobalt fill, 8px radius, 14px/600 label. Hover shifts to `{colors.primary-hover}` and lifts 1px. It is the only cobalt fill on the page.

**`button-download`** - larger primary used in hero and closing CTA: 44px tall, includes an OS glyph and a caption line (`v0.2.0 - Windows installer`).

**`button-secondary`** - charcoal fill with hairline border. Used for "View source" and "Read the docs".

**`button-ghost`** - text-only, for tertiary nav actions.

### Cards

**`feature-card`** - `{colors.surface}` at 16px radius with a hairline. Holds an icon, a 24px headline, body copy, and optionally a mini diagram. No shadow.

**`gradient-spotlight-card`** - the Framer inheritance: a 24px-radius card whose background is the cobalt-ice-violet gradient at full saturation for one or two moments on the page, with white type. Never a section background.

**`terminal-window`** - a fake terminal in `{colors.canvas-deep}` with three hairline window dots, mono type and a blinking caret. Commands are copyable.

### Data Display

**`chunk-segment-map`** - 10px tall, 4px radius, canvas fill, hairline border. Segments are proportional byte ranges: cobalt when complete, ice while active, `{colors.hairline-strong}` while pending. Animated with width transitions and a subtle ice pulse on the active segment.

**`progress-track`** - 6px pill track used inside the product mockup.

**`stat-block`** - 56px tabular number with a 12px mono caption below.

**`keycap`** - 20px high, 4px radius, raised surface, 1px strong hairline; used for `Ctrl+V`, `Space`, `Delete`.

**`badge-protocol`** - mono 11px uppercase chip: `HTTP`, `TORRENT`, `STREAM`, each tinted with its protocol color at 14% alpha.

**`badge-status`** - same chip shape for `LIVE`, `PAUSED`, `VERIFIED`, `AWAITING URL`.

## Motion

Motion is part of the system, not an afterthought. Everything follows **data-flow**: content enters along the axis it would travel in the product.

| Token | Value | Use |
|---|---|---|
| `{motion.duration-instant}` | 100ms | Button press, badge swap |
| `{motion.duration-fast}` | 200ms | Hover, focus, chip toggle |
| `{motion.duration-base}` | 400ms | Card reveal, chunk segment fill |
| `{motion.duration-slow}` | 700ms | Section reveal, stat count-up |
| `{motion.duration-cinematic}` | 1200ms | Hero mockup assembly |
| `{motion.ease-out-expo}` | cubic-bezier(0.16, 1, 0.3, 1) | Entrances |
| `{motion.ease-in-out}` | cubic-bezier(0.65, 0, 0.35, 1) | Loops, morphs |
| `{motion.ease-spring}` | cubic-bezier(0.34, 1.56, 0.64, 1) | Hover lift, magnetic CTA |

Signature moments:

1. **Hero assembly:** the Siphon window scales from 0.96 to 1 while the chunk map fills left to right; one slow chunk is visibly split and stolen by an idle connection (three segments become four, the ice segment moves).
2. **Scroll reveals:** `{motion.reveal-distance}` 16px rise plus opacity, staggered by `{motion.stagger-step}` 60ms, `whileInView` once.
3. **Count-up stats:** numbers interpolate with tabular figures so the width never jumps.
4. **Bandwidth sparkline:** the polyline draws itself over 1.2s when the performance section enters.
5. **Magnetic CTA:** the Download button follows the pointer by at most `{motion.magnetic-max}` 6px, spring easing, disabled on touch.

**Reduced motion:** with `prefers-reduced-motion: reduce`, all transforms and count-ups become a 150ms crossfade; the chunk map renders its final state immediately.

## Do's and Don'ts

### Do

- Keep one accent per viewport: cobalt for action, ice for live data.
- Use hairlines and the surface ladder instead of shadows.
- Let the product mockup be the hero image.
- Set every number with `tnum` and `cv05`.
- Use one or two gradient cards per page, never gradient sections.
- Animate data: fill, split, steal, complete.
- Respect `prefers-reduced-motion`.

### Don't

- Don't ship a light mode.
- Don't use emoji as icons or decoration.
- Don't use neon overload, glitch text, or particle fields.
- Don't introduce a second brand accent outside the protocol colors.
- Don't put drop shadows on flat cards.
- Don't animate something that does not represent data.
- Don't use marketing cliches ("revolutionary", "game-changing") or exclamation marks.

## Responsive Behavior

| Name | Width | Key Changes |
|---|---|---|
| Desktop-XL | 1440px | Default; 1200px container |
| Desktop | 1200px | 3-up feature grid |
| Tablet | 1024px | 3-up to 2-up; hero display 88px to 64px |
| Mobile-Lg | 768px | Single column; nav collapses; display 48px |
| Mobile | 480px | Display 36px; CTA full-width; mockup simplified |

Touch targets stay at least 44px for the primary CTA and at least 40px for icon buttons.

## Iteration Guide

1. Decide the surface level of a section before styling it: canvas, surface, or gradient card.
2. Reference components by token name (`{components.feature-card}`, `{components.chunk-segment-map}`).
3. Every new number on the page gets `.telemetry`.
4. Every new animation gets a reduced-motion fallback in the same change.
5. Keep the hero and the closing CTA as the only gradient moments unless a third is justified.
6. Run the frontend checks (`npm run lint`, `npm run typecheck`, `npm test`, `npm run build`) after any site change.

## Provenance

Synthesized from `design-md/linear.app`, `design-md/framer`, `design-md/raycast`, `design-md/x.ai`, `design-md/vercel` and the Siphon application `DESIGN.md`. It is an original system for Siphon, not a copy of any analyzed brand, and no third-party trademarks or logos are used.

## Known Gaps

- The site does not exist yet; this document defines the direction only.
- Real product screenshots are not available; the hero mockup will be built in code (SVG/CSS).
- Download URLs and the GitHub repository links are placeholders until the site's spec is written.
- Copy is not final; the tone is defined but the headlines are not.
