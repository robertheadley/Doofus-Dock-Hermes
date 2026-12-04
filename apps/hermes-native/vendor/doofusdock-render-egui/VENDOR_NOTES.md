Source: https://github.com/robertheadley/doofusdock
Source revision: 1abdf98bf0076ff00bc51e1c1fc839651b7e8579
Local Hermes changes: none.
License: LICENSE (MIT).
The standalone vendor manifest retains the upstream accesskit_consumer and base64 dev-dependencies so native A2UI renderer and accessibility contract tests compile outside the full DoofusDock workspace.
The renderer's A2UI tests use root-relative copper-deck and blind-ceramic compiled theme packages; pinned copies live under apps/hermes-native/themes and are documented there.
