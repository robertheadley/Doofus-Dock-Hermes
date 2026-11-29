# Vendored DoofusDock test fixtures

These two theme manifests are copied byte-for-byte from the pinned DoofusDock main snapshot 679778e1e05b6f05786f91129bf8e05d5720db74. The upstream core source has root-relative include_str! paths in its tests; keeping these fixtures here makes standalone tests of the vendored package compile without copying the full DoofusDock demo or asset tree. Hermes does not load these files as runtime theme configuration.

Source license: MIT; see apps/hermes-native/vendor/doofusdock-core/LICENSE.
The DoofusDock copper-deck and blind-ceramic compiled theme packages are mirrored here byte-for-byte from the same pinned main revision for the vendored renderer's native A2UI theme-switch and accessibility contracts. These assets are test-only and are not loaded as Hermes runtime defaults.
