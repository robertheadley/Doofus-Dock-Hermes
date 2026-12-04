# Doofus Code workspace viewpoints

**Product requirement:** The workspace can morph between ways of looking at
the same work. This is part of the identity of Doofus Code, not a different
agent mode, a theme change, or a new session. Names and behavior remain Doofus;
other apps are layout references, not skins to reproduce.

| View | What it puts first |
| --- | --- |
| Chat | ChatGPT-like conversation and a stable composer. Task details, files, and tools are available without dominating the screen. |
| Agent workspace | Codex-like task status, changes, and review next to the conversation. |
| Canvas | Gemini-like conversation beside the artifact or canvas being built. |
| IDE | File tree, editor/preview, chat, and a bottom tool dock. |
| Workbench | The brown-and-cream modular view: files and real task status left, chat center, viewer/artifacts/canvas right, and test/terminal/log output below. |

## What must not change

Choosing a view moves the existing panels. It does not open a new
session, change models, switch project, send a draft, approve a tool,
stop a running task, or restart a provider. The current conversation,
draft and cursor, selected files and artifact, terminal process and output,
pending approvals, and task progress keep their identity and state.
Preserve focus on the same control when it still exists; otherwise restore it
to the nearest sensible control. Hidden panes retain their state.

## Implementation direction

- Reuse Doofus Dock profiles, canonical panel IDs, and presentation
  [Morph](../apps/hermes-native/vendor/doofusdock-presentation/src/lib.rs).
  The current native host can apply profiles, but its renderer projects the
  new layout directly; it does not yet play a workspace morph.
- Use deterministic profile selection and timing. Interpolate existing pane
  geometry rather than replacing the workspace or taking screenshots of live
  content. If a second view is selected mid-transition, start from the current
  rendered positions. Do not run a model to compute known layout changes.
- Workspace profiles and themes are separate choices. The Workbench theme may
  style a Chat or IDE layout as well as the Workbench view. Save the person's
  last view and existing custom layouts. Offer reduced motion and an instant
  switch that produces the identical final layout.
- Keep this optional for the hands-off workflow. Choosing a view is never
  required to start, continue, or finish a task.

## First release acceptance

Start by morphing between **Chat** and **IDE** from the existing workspace
selector. In a visible Windows build, switch while a response streams, a
draft is open, a file is selected, and a terminal process is running.
Verify those states are the same afterward, that no submission or process
start was duplicated, and that the selected view persists. Repeat with a
rapid second switch and with reduced motion. Use real samples for both
common screen sizes and a narrow window. Add the other named views on the
same contract after that path is proven.

The [project UI grammar contract](DOOFUS_UI_GRAMMAR.md) covers consistency
within each viewpoint; it does not own view state or Dock transitions.
