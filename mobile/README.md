# Workstation Remote Access

Run from the Ember repository on the paired Windows PC. Quit Workstation from its
tray icon and stop any previous bridge before updating. Leave USB debugging
authorized on one phone. The update keeps the Android package ID, pairing, desktop
executable location and native Ember transcripts.

    pwsh -File mobile/install.ps1 -CheckOnly
    pwsh -File mobile/install.ps1

The update starts the PC bridge. If you reboot, launch Workstation and run
`pwsh -File mobile/start.ps1` once. Keep this console running. The phone talks to
the PC on port 8766 over ADB reverse or the paired Tailscale IP. The PC restores
the saved phone's USB mapping. No public network listener is required.

## Chats

Open the pinned Orchestrator from any project. The second tab opens Evaluator.
Orchestrator defaults to Automatic and High. Automatic chooses Neon at or above
80% remaining on Gemini Models' weekly allowance and Sonnet below that. An
explicit provider selection overrides automatic routing. Usage is checked at
startup and every three minutes. If there is no recent reading, Automatic uses
Neon and indicates the missing quota. Evaluator defaults to Sonnet High.

History is on the PC in %APPDATA%/AntigravityRemote/jobs.sqlite3. The first start
imports the bound chats' previous text for display. Earlier native threads and
their image files stay on disk. A new provider or $reset inserts a divider and
starts a new context. Changing only effort preserves context. Each answer uses
up to 24 recent messages since the last divider, a 20,000-character history
budget and up to two recent images. Images are converted to JPEG for transfer.

- Ordinary messages stay conversational. Ctrl+V pastes a picture on desktop.
  On Android use +, Paste or the keyboard's image clipboard. Send one picture per turn.
- $plan [topic] requests a plan without starting a worker.
- $reset clears the active context, retaining the transcript.
- $dispatch codex inspect the build logs queues one read-only Codex worker.
- $dispatch implement <brief> requests a Codex workspace change.
- $dispatch [provider=gemini effort=high] <brief> accepts explicit worker preferences.
  Specify cwd in the header for a project other than Ember.

Worker assignments and results are shared with the configured providers.
Evaluator reviews the submitted evidence. The bridge delivers completed and
failed jobs to Orchestrator. Check Threads for the full report. Stop in a chat
interrupts that reply. Use Threads to cancel a worker. Do not expose the pairing
token. Anyone holding it can request work with local execution permissions.

## Build and test

    npm run export
    npm --prefix ../Shell run tauri -- build --bundles nsis
    pwsh -File mobile/build.ps1
    python -B -m unittest discover -s mobile

The Android build uses the sibling Android/remote/app source and SDK settings.
The PC bridge requires Python, Pillow, agy, claude, and the existing pairing.
For Codex jobs use the standalone CLI in builds/worker-cli or the installed codex.
The combined installer expects staged artifacts in builds/Workstation. To test
the compiled package without live work, stop the bridge and run
`python -B mobile/check_sync.py`. It binds loopback only and uses a temporary database.
