# Albers: native color checks

Albers is the deterministic color branch of the legacy Doofus Quality Core.
This Rust slice ports the concrete color math and named thresholds from the
[original domain](https://github.com/robertheadley/Hermes-Doofus/blob/0278571393b0ae98fd016b67cfd32f66cee986ee/doofus_hermes/domain/albers.py)
and [service](https://github.com/robertheadley/Hermes-Doofus/blob/0278571393b0ae98fd016b67cfd32f66cee986ee/doofus_hermes/services/albers.py).
It does not need Python, a model, a running Gateway, or a project database.
It does not change the palette or compete with Dock's theme compiler.

Run the packaged executable with JSON on standard input, for example in
PowerShell:

```powershell
'{"foreground":"#684734","background":"#f0e2c7","distinguish_from":"#f97316"}' |
  .\hermes-native.exe --doofus-albers-check
```

Supply opaque, resolved sRGB colors in `#RGB` or `#RRGGBB` form. Invalid
colors, transparency, CSS variables and other unresolved syntax are rejected.
Resolve tokens in their intended variant and composite transparent colors
onto the actual backdrop before making this check. The result includes:

- Full-precision contrast and numeric thresholds for normal text, large
  text, and applicable non-text UI. A measurement is not a claim of whole-UI
  accessibility or that a particular threshold applies to the element.
- OKLCH coordinates for both supplied colors.
- If `distinguish_from` is supplied, OKLab distance between that color and
  `foreground`. The 0.08 benchmark is a Doofus Albers heuristic, not WCAG
  compliance or a substitute for non-color cues.

The [built-in UI rule](DOOFUS_PROMPT_COMPILER.md#built-in-design-grammar-rule)
points design work to this check when relevant. The existing project's
semantic theme tokens and components remain authoritative. The check does
not yet resolve theme tokens, find changed color pairs or run automatically
in the agent's task completion gate. Legacy Quality Core workflow, gamut
mapping, and rendered/theme-wide accessibility checks are out of scope for
this slice; a later integration should pass measured pairs to the existing
task evidence path rather than build a second policy engine.
