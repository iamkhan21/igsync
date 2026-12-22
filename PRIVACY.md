# How igsync handles your data

The Windows app connects directly to both services over HTTPS. It has no
igsync account, analytics service or intermediary sync server.

## When you load a week

- Intervals.icu receives your API key and the date range. igsync reads planned
  workouts and checks activities for matches so it can skip completed plans.
- iGPSPORT receives your login email and password. The app uses the returned
  access token to check your custom workouts, and keeps it in memory for up to
  30 minutes. The token is never written to disk.

## When you send a workout

iGPSPORT receives the converted workout, including its title, description,
step names, durations and targets. Check free-text notes for private details.
Sending an update can replace the corresponding custom workout.

## Workout cleanup

When you review uploads or enable startup cleanup, igsync reads up to 90 days
of plans and activity matches and checks custom workout details on iGPSPORT.
It stores your preferences and fingerprints of verified workout details in
the local settings file. Only selected manual removals or enabled automatic
cleanup send deletion requests to iGPSPORT.

## Updates

Release builds contact GitHub at startup and on manual checks to read release
metadata. GitHub receives normal network information such as your IP address.
The updater uses a separate client without training credentials or workout
data. Downloading the installer requires confirmation.

## Removing local data

1. In **Accounts**, choose **Forget credentials** and confirm. This removes
   the password and API key from Windows Credential Manager and clears the
   saved email, upload history and in-app workout cache. It does not revoke
   the key at Intervals.icu or change your password at iGPSPORT.
2. Do this before uninstalling. Windows may retain saved credentials after
   uninstall. Other programs running as your Windows user may access them.

The email, workout IDs and fingerprints are stored in plain text in
`%APPDATA%\local.igsync.desktop\settings.json`. Changing the login email
or API key resets upload history and may cause duplicate uploads.

These steps leave workouts in your online accounts. Manage those directly
with each service. Before sharing screenshots, hide account details, workout
names, dates and any private notes.
