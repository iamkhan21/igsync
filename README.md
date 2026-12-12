# igsync

A small personal Tauri app with one job: push **planned workouts** from your
intervals.icu calendar to **iGPSPORT custom workouts**, so they reach your
iGPSPORT bike computer through the iGPSPORT app.

The iGPSPORT API calls and the workout conversion are ported from
[intervalssync](https://github.com/iamkhan21/intervalssync) (MIT), with the
Python code rewritten in Rust.

## How it works

1. Logs in to iGPSPORT (`/service/auth/account/login`, Bearer token).
2. Reads `GET intervals.icu/api/v1/athlete/0/events?category=WORKOUT&resolve=true`
   for the chosen date range (basic auth, user `API_KEY`).
3. Converts each workout's `workout_doc` (steps, repeats, %FTP / watts / HR /
   cadence targets) to an iGPSPORT `EditCustomWorkOut` body and posts it.
4. Remembers `intervals event id → iGPSPORT workoutId` and a fingerprint of what was
   sent in `settings.json`, so re-runs skip workouts that are already there. A workout
   edited in intervals.icu since (steps, notes, or watts after an FTP change) shows as
   *Changed* and Send updates it in place. If you delete a workout in iGPSPORT, it
   shows as *New* again.

Only bike workouts are sent (Ride, MTB, Gravel, Virtual, …).

## Where things are stored

| What | Where |
|---|---|
| iGPSPORT password, intervals.icu API key | Windows Credential Manager (`igpsport-password.igsync`, `intervals-api-key.igsync`) |
| Login email, upload map | `%APPDATA%\local.igsync.desktop\settings.json` |

## Project layout

| Path | What |
|---|---|
| `src-tauri/` | Rust backend: iGPSPORT + intervals.icu clients, workout conversion |
| `src/` | UI: Svelte 5 + TypeScript, Tailwind v4, shadcn-svelte components |
| `src/app.css` | Design tokens (colours, zones, radius) for light and dark |
| `src/lib/components/ui/` | shadcn-svelte components, copied in and owned here (`npx shadcn-svelte@latest add <name>`) |
| `src/lib/state.svelte.ts` | App state and actions; the only code that calls the backend |
| `src/lib/mock.ts` | Fake backend so the UI runs in a plain browser |

Dependency versions are pinned exactly (`.npmrc` has `save-exact=true`; Rust is pinned by `Cargo.lock`).

## Run / build

Prerequisites: Rust (`rustup`), Microsoft C++ Build Tools, Node.js. WebView2 is already part of Windows 11.

```powershell
npm install
npm run icons      # once: generates src-tauri/icons from app-icon.svg
npm run dev        # run the app
npm run ui         # UI only, in a browser at http://localhost:1420, with mock data
npm run check      # type-check the UI
npm test           # unit tests for the workout conversion
npm run build      # installer, copied to ./release
```
