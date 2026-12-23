# Swach

[![Linting](https://github.com/shipshapecode/swach/actions/workflows/lint.yml/badge.svg)](https://github.com/shipshapecode/swach/actions/workflows/lint.yml)
[![Ember](https://github.com/shipshapecode/swach/actions/workflows/ember.yml/badge.svg)](https://github.com/shipshapecode/swach/actions/workflows/ember.yml)
[![Tauri](https://github.com/shipshapecode/swach/actions/workflows/tauri.yml/badge.svg)](https://github.com/shipshapecode/swach/actions/workflows/tauri.yml)

Swach is a modern color palette manager.

<a href="https://swach.io/">
  <img width="1728" 
    alt="Swach homepage showing the app running." 
    src="https://user-images.githubusercontent.com/2640861/194164254-4504e8f3-497c-43b2-8eb9-4bcacd1a69c8.png"
  />
</a>

**[Swach is built and maintained by Ship Shape. Contact us for web and native app development services.](https://shipshape.io/)**

## Prerequisites

You will need the following things properly installed on your computer.

- [Git](https://git-scm.com/)
- [Node.js](https://nodejs.org/)
- [pnpm](https://pnpm.io/)
- [Ember CLI](https://ember-cli.com/)
- [Google Chrome](https://google.com/chrome/)
- [Rust](https://www.rust-lang.org/) and the [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/) for your OS

### Linux System Requirements

Building from source on Linux needs the Tauri webview and tray libraries, plus the X11 and PipeWire libraries the color picker samples the screen with. On Debian or Ubuntu, these are the packages CI installs:

```bash
sudo apt-get install libwebkit2gtk-4.1-dev libayatana-appindicator3-dev \
  librsvg2-dev libxdo-dev libssl-dev libx11-dev libpipewire-0.3-dev libspa-0.2-dev \
  libclang-dev
```

**Wayland Users:** The color picker uses PipeWire + XDG Portal on Wayland (no external tools needed). See the [hue-hunter README](https://github.com/RobbieTheWagner/hue-hunter) for more details.

## Installation

- `git clone <repository-url>` this repository
- `cd swach`
- `pnpm install`

## Architecture

Swach is an Ember.js app inside a [Tauri](https://tauri.app/) shell:

- **Ember.js** with Embroider and Vite (`vite.config.ts`) builds the interface into `dist/`.
- **Tauri** (`src-tauri/`) is the Rust side. It runs the menu bar or tray window, the color picker through hue-hunter's sampler, settings, auto start and updates.
- **`app/services/platform.ts`** is the only part of the Ember app that calls into Tauri.

Setting `SWACH_NATIVE=true` builds the Ember app for Tauri. It switches the router to `hash` location and the root URL to `''`.

## Running / Development

### Desktop app

- `pnpm tauri dev` - Starts the Ember dev server and opens Swach in Tauri with hot-reload

### Web Development

- `pnpm start` - Starts just the Ember app for web development
- Visit your app at [http://localhost:4200](http://localhost:4200).
- Visit your tests at [http://localhost:4200/tests](http://localhost:4200/tests).

### Linting

- `pnpm lint`
- `pnpm lint:fix`

### Testing

- `pnpm test:ember` - Builds and runs the Ember tests in Chrome
- `pnpm test:tauri` - Runs the same tests inside the Tauri webview

### Building

- `pnpm tauri build --no-sign` - Builds unsigned installers for the current platform into `src-tauri/target/release/bundle/`. Without `--no-sign`, the build needs `TAURI_SIGNING_PRIVATE_KEY` to sign the updater artifacts, which only the release workflow has.

Release builds are signed and notarized on macOS. Windows builds are unsigned.

## Releasing

- Bump the version with:

```bash
release-it
```

Choose the appropriate major, minor, patch, beta, etc version in the prompt.

GitHub Actions then builds every platform from the new tag, uploads the installers and the updater's `latest.json` to a draft release, and publishes it once every platform is there.
