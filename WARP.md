# WARP.md

This file provides guidance to WARP (warp.dev) when working with code in this repository.

## About Swach

Swach is a modern color palette manager built as a menubar/system tray Tauri app with an Ember.js frontend. It features color picking with a pixel-perfect magnifier (powered by the hue-hunter package), palette management, contrast checking, and cloud sync.

## Common Commands

### Development
- `pnpm start` - Start Ember web app only (dev server at http://localhost:4200)
- `pnpm tauri dev` - Start the Tauri app with hot-reload

### Testing
- `ember test` - Run Ember tests once
- `ember test --server` - Run Ember tests in watch mode
- `pnpm test:ember` - Build and run Ember tests in CI mode
- `pnpm test:tauri` - Build the Tauri app with the test harness and run the Ember tests inside its webview

### Linting & Formatting
- `pnpm lint` - Run all linters (JS, CSS, templates, types)
- `pnpm lint:fix` - Auto-fix all linting issues and format code
- `pnpm format` - Format code with Prettier

### Building & Packaging
- `pnpm tauri build --no-sign` - Build unsigned installers for the current platform into `src-tauri/target/release/bundle/` (signing the updater artifacts needs `TAURI_SIGNING_PRIVATE_KEY`, which only the release workflow has)

### Release
- `release-it` - Interactive release process (tags, changelog, push)

## Architecture Overview

### Tech Stack
- **Frontend**: Ember.js with Embroider (modern build system), TypeScript, Tailwind CSS v4
- **Build Tool**: Vite (via @embroider/vite for fast dev and optimized production)
- **Desktop**: Tauri 2 (`src-tauri/`), a Rust menubar/tray app around the Ember webview
- **Data Layer**: Orbit.js (client-side ORM with sync strategies)
- **Storage**: IndexedDB (local), AWS Cognito + API Gateway (cloud sync)
- **Color Picker**: hue-hunter package (cross-platform magnifying color picker with Rust-powered pixel sampling)

### Ember + Tauri Integration

The app works in two modes, controlled by the `SWACH_NATIVE` environment variable:

**Native Mode** (`SWACH_NATIVE=true`, set by `pnpm build:native` and `pnpm start:native`):
- Router uses `hash` location type
- Root URL is `''` (empty string)

**Web Mode** (default):
- Router uses `history` location type
- Root URL is `/`
- App runs on Vite dev server (http://localhost:4200)

Configuration logic is in `config/environment.js`. Tauri runs `build:native` before a build and `start:native` before `tauri dev` (`src-tauri/tauri.conf.json`). Vite config: `vite.config.ts`.

### Data Architecture (Orbit.js)

Swach uses Orbit.js for sophisticated offline-first data management with three synchronized data sources:

**Data Sources** (`app/data-sources/`):
- `store` - In-memory cache (primary interface, ember-orbit Store)
- `backup` - IndexedDB persistence (local backup)
- `remote` - JSON:API remote sync (AWS API Gateway, authenticated users only)

**Models** (`app/data-models/`):
- `palette` - Collection of colors with metadata (name, isColorHistory, isFavorite, isLocked, colorOrder array)
- `color` - Individual color with RGBA values, computed hex/hsl/rgba getters

**Sync Strategies** (`app/data-strategies/`):
Coordinate data flow between sources. Key strategies:
- `store-backup-sync` - Persist all store changes to IndexedDB backup
- `store-beforequery-remote-query` - Query remote before local queries (when authenticated)
- `store-beforeupdate-remote-update` - Push local updates to remote (when authenticated)
- `remote-store-sync` - Pull remote changes to store
- Error handling strategies for remote failures

**Data Service** (`app/services/data.ts`):
- Manages coordinator activation and synchronization
- Ensures single color history palette exists
- Handles data restoration from backup on app start
- Provides `activate()` and `synchronize()` methods

**Important**: Relationships are tracked via the `colorOrder` array attribute on palettes (workaround until Orbit supports ordered relationships). When working with palette colors, respect this order array rather than the `colors` relationship alone.

### Tauri Architecture

**Rust side** (`src-tauri/src/`):
- `main.rs` - App setup, plugins, global shortcuts, deep links (`swach://`)
- `menubar.rs` / `tray.rs` - The menubar or tray window
- `commands.rs` - Commands the Ember app invokes
- `picker.rs` - Color picker windows, using hue-hunter's Rust sampler (`hue-hunter-sampler` crate) and its prebuilt magnifier page
- `settings.rs` - Native settings stored with tauri-plugin-store
- `updater.rs` - Background update checks against `latest.json` on the latest GitHub release

**Ember side**: `app/services/platform.ts` is the only code that calls Tauri. It types every command and event.

**Color Picker**:
- Uses the `hue-hunter` package (https://github.com/RobbieTheWagner/hue-hunter)
- Platform-specific sampling:
  - macOS: Core Graphics APIs
  - Linux X11: XGetImage/XGetPixel (native, no deps)
  - Linux Wayland: XDG Portal + PipeWire (persistent token saved to `~/.local/share/hue-hunter/screencast-token`)
  - Windows: GDI GetPixel API
- Color naming via `color-name-list` and `nearest-color` packages

### Authentication & Cloud Sync

**AWS Cognito** (`ember-cognito` addon):
- User pools for authentication
- Identity pools for AWS credentials
- Config in `config/environment.js` (poolId, clientId, identityPoolId)

**Session Service** (`app/services/session.ts`):
- Wraps ember-simple-auth session
- Provides `isAuthenticated` state

**Remote Sync**:
- Only activates when user is authenticated
- JSON:API communication with AWS API Gateway
- Coordinates palettes and colors bidirectionally
- Handles conflict resolution (remote preferred for color history palette)

### Component Structure

**Key Components** (`app/components/`):
- Color picker integration (launches the picker through the platform service)
- Palette management (create, edit, delete, reorder)
- Color contrast checker
- Settings panels (cloud, data management)
- Welcome/onboarding flow

**Styling**:
- Tailwind CSS v4 (`@tailwindcss/vite` plugin)
- Custom styles in `app/styles/`
- Component-scoped styles using template-tag components (`.gts` files)

### Routes & Navigation

**Main Routes** (`app/routes/`, `app/router.ts`):
- `/colors` - Main color picker and palette view
- `/contrast` - WCAG contrast checker
- `/kuler` - Color harmony generator
- `/palettes` - Palette library view
- `/settings` - Settings with nested routes (cloud, data)
- `/welcome` - First-run onboarding flow

### Testing

**Ember Tests** (`tests/`):
- QUnit + ember-qunit
- Integration and unit tests
- Test selectors via ember-test-selectors
- Testem for test running (Chrome via `testem.cjs`, the Tauri webview via `testem-tauri.cjs`)


## Important Notes

### SWACH_NATIVE Environment Variable
This flag switches between web and native modes. The `build:native` and `start:native` scripts set it, and Tauri runs them.

### hue-hunter Color Picker
- The Rust sampler is compiled into the Tauri binary as the `hue-hunter-sampler` crate (`src-tauri/Cargo.toml`)
- The magnifier page is copied from `node_modules/hue-hunter/.vite/renderer` into `dist/magnifier` by `vite.config.ts`
- See hue-hunter README for Rust sampler details: https://github.com/RobbieTheWagner/hue-hunter

### Linux Platform Considerations
- X11 and Wayland support via hue-hunter's Rust sampler
- X11: Native direct capture (fast, no deps)
- Wayland: PipeWire + Portal (requires permission on first use, token saved to `~/.local/share/hue-hunter/screencast-token`)
- Build dependencies: `libx11-dev`, `libpipewire-0.3-dev` (see hue-hunter README)
- Tauri build dependencies: see the Linux step in `.github/workflows/tauri.yml`

### Code Signing & Notarization
- macOS: release builds are signed and notarized by `tauri-apps/tauri-action` in `.github/workflows/release.yml` (`APPLE_CERTIFICATE`, `APPLE_ID`, `APPLE_PASSWORD`, `APPLE_TEAM_ID`)
- Updates are signed with `TAURI_SIGNING_PRIVATE_KEY`; the public key is in `src-tauri/tauri.conf.json`
- Windows: the NSIS installer is shipped unsigned. Its hook in `src-tauri/windows/hooks.nsh` removes Swach 2 (Electron) first

### Package Manager
- Uses **pnpm** (v10.27.0)
- Node.js >= 24 required
- pnpm patches applied for ember-local-storage and object-inspect

### Sentry Error Tracking
- Integrated in the Ember app with `@sentry/ember`
- Initialized in `app/app.ts`
- Uses release version from `package.json`

### Color History Palette
The app maintains exactly one palette marked with `isColorHistory: true` to track recently picked colors. The `data` service enforces this constraint during synchronization, preferring the remote version if multiple exist.

### Orbit.js Schema Migrations
The `SCHEMA_VERSION` in `config/environment.js` can be incremented to trigger migrations. The backup source has a hacky `recreateInverseRelationshipsOnLoad` flag for relationship migrations (see data service comments).

## File Organization

- `app/` - Ember application code (components, routes, services, models, styles)
- `src-tauri/` - Tauri app: Rust source, config, icons, Windows installer hooks
- `config/` - Ember environment configuration
- `tests/` - Ember test suite
- `public/` - Static assets (copied to build output)
- `patches/` - pnpm patches for dependencies
- `ember-cli-build.js` - Ember CLI build configuration (legacy, mostly unused with Embroider)
- `vite.config.ts` - Vite configuration for the Ember app
