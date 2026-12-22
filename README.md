# igsync · Intervals.icu to iGPSPORT

**igsync** is an unofficial Windows desktop app for sending structured cycling
workouts from your [Intervals.icu](https://intervals.icu/) calendar to iGPSPORT.
Preview a week of training, inspect power targets interval by interval, then
send one workout or a batch to your iGPSPORT custom workouts.

Sync is one-way. Use the iGPSPORT mobile app to transfer workouts to your bike
computer. igsync does not upload recorded rides to Intervals.icu.

## Get started on Windows

1. If a Windows installer is available under **Releases**, run the setup file.
   Otherwise [build from source](#run--build).
2. Open **Accounts** from the settings icon. Enter your Intervals.icu API key
   and your iGPSPORT email and password. Choose **Save**.
3. Select a week and open a workout to check its steps. Review the description
   too, since it can contain notes that will be shared with iGPSPORT.
4. Choose **Send this workout** or use the week's **Send** button. You can
   exclude individual workouts from the batch.
5. Check your custom workouts in iGPSPORT. If you edit a plan in Intervals.icu,
   refresh the week and choose **Send update** for the changed workout.

**Missing a workout?** Check that it's a cycling workout with structured steps,
scheduled for today or later. Completed and past workouts are skipped. Use
**Refresh now** if you edited the calendar recently.

See [Privacy](PRIVACY.md) for data sharing and removal, and
[Security](SECURITY.md) for private reporting instructions.

The iGPSPORT API calls and the workout conversion are ported from
[intervalssync](https://github.com/iamkhan21/intervalssync) ([MIT notice](THIRD_PARTY_NOTICES.md)), with the
Python code rewritten in Rust.

## Workout names and cleanup

Open **Settings → Workouts** to preview six naming formats. The default keeps
the original title. For example, **Date + name + duration** produces
**23 Dec · Sweet Spot · 1h 30m**. Saving a format can mark upcoming uploads
as **Changed**. Use **Send update** to apply the name on iGPSPORT.

**Review old uploads** lists matching completed or missed plans from the last
90 days. Save your filters first, then select individual custom workouts and
confirm removal. The default delay is seven days after the scheduled date.
With no delay, completed plans are eligible on the day of the ride and
missed plans become eligible the next day.

**Remove automatically on startup** is off by default. If enabled, igsync
checks once after the first successful week load on startup. It only removes
uploads with a matching verification fingerprint from iGPSPORT. Older uploads
without this extra check require manual review. Plans missing from the calendar
or with changed contents are skipped. Cleanup never targets recorded rides
or Intervals.icu events. Removal is permanent.

## Updates

[Download the latest Windows release](https://github.com/iamkhan21/igsync/releases/latest)
or [read the changelog](https://github.com/iamkhan21/igsync/releases/latest/download/CHANGELOG.md).

Windows release builds check GitHub Releases at startup. You can also select
**Check for updates** in the top bar. Choose **Later** or **Install update**.
The app verifies the installer signature before launching it. Maintainers can
follow the [release guide](RELEASING.md).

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

Every step needs a time. A workout with a step set only by distance shows as
*Can't send*, because leaving that step out would change the workout. Heart rate
targets given as a percentage or a range of zones need your threshold or maximum
heart rate in intervals.icu. Without it, those steps are sent with no target.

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
npm ci
npm run dev        # run the app
npm run ui         # UI only, in a browser at http://localhost:1420, with mock data
npm run check      # type-check the UI
npm run test:ui    # test the workout profile helpers
npm test           # unit tests for the workout conversion
npm run build      # installer, copied to ./release
```

## License

[MIT](LICENSE) · [Third-party notices](THIRD_PARTY_NOTICES.md)
