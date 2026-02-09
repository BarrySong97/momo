# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## Build and Development Commands

```bash
# Development
pnpm dev                  # Run full Turbo dev graph (server + web)
pnpm dev:server           # Run only server dev process
pnpm dev:website          # Run Next.js website dev server
pnpm dev:desktop          # Run Tauri desktop dev flow

# Build
pnpm build                # Build server + web + desktop
pnpm build:server         # Build server binary (apps/server/dist/server)
pnpm build:web            # Build Vite web app
pnpm build:website        # Build Next.js website
pnpm build:desktop        # Build Tauri desktop app

# Quality checks
pnpm typecheck            # Type check all workspaces
pnpm lint                 # Lint (primarily apps/website and apps/web)
pnpm test                 # Run Vitest
```

## Running Tests

```bash
# Run all tests
pnpm exec vitest run

# Run single test file
pnpm exec vitest run path/to/file.test.ts

# Run web app tests with web config
pnpm exec vitest run --config apps/web/vitest.config.ts apps/web/src/path/to/file.test.tsx

# Run tests matching a name
pnpm exec vitest run -t "test name"

# Watch mode for development
pnpm exec vitest --config apps/web/vitest.config.ts apps/web/src/path/to/file.test.tsx
```

## Architecture Overview

**Monorepo** using pnpm workspaces + Turbo. Package manager is `pnpm@10.12.1`.

### Apps
- `apps/server` - Bun + Hono server with oRPC endpoints and SQLite (Drizzle)
- `apps/web` - Vite + React 19 web UI with TanStack Router and Query
- `apps/website` - Next.js marketing website

### Packages
- `packages/api` - oRPC contracts, routers, schemas, and client factory
- `packages/db` - Drizzle ORM + Bun SQLite database layer
- `packages/ui` - Shared React UI components (shadcn/ui based)
- `packages/shared` - Shared types and utilities
- `packages/desktop` - Tauri v2 wrapper (runs server as sidecar)

### Data Flow
1. **Web/Desktop** uses oRPC client (`packages/api/src/client.ts`) with TanStack Query
2. **Server** exposes oRPC procedures at `/rpc/*` via Hono
3. **Database** operations through `@lumo/db` which provides typed CRUD methods

## Key Conventions

### UI Components
- Install all UI components (shadcn/ui) in `packages/ui`
- Apps consume via `@lumo/ui` exports, not local duplicates
- `components.json` lives only in `packages/ui`

### Code Style
- TypeScript strict mode throughout
- Use `import type` for type-only imports
- Import order: external packages, workspace aliases, relative imports
- Path aliases: `@/*` in `apps/web` and `apps/website`
- Follow existing file style (semicolons vary by package)

### API Development
- Contracts in `packages/api/src/contracts`
- Schemas in `packages/api/src/schemas`
- Routers in `packages/api/src/routers`
- Throw typed contract errors (e.g., `errors.NOT_FOUND()`) in routers

### Naming
- React components: `PascalCase` (e.g., `ItemList.tsx`)
- Hooks: `useXxx`
- Zod schemas: `XxxSchema`
- Constants: `UPPER_SNAKE_CASE`

## Environment Variables

### Server
- `PORT` - Server port (default: 3001)
- `LUMO_DB_PATH` - SQLite database path (default: ./lumo.db in dev)
- `CORS_ORIGIN` - Comma-separated allowed origins

## Runtime Requirements

- Node.js 18+ for most operations
- Bun required for server runtime/build
- Rust/Tauri toolchain for desktop builds
