# Implementation inventory

Read the [backend](SUBSYSTEMS_BACKEND.md), [Dock](SUBSYSTEMS_DOCK.md),
[host and audio](SUBSYSTEMS_HOST_AUDIO.md), and [adjacent](ADJACENT.md) reviews
together. The [snapshot provenance](snapshot-provenance.json) records source
hashes and limitations. The original machine inventories and raw AGY transcripts
remain in the local audit workspace. The [implementation record](IMPLEMENTATION.md)
links the current validation evidence.

## Evaluation scale

**Sufficient** means the current design fits the observed contract and no concrete reason to replace it was found. **Improvable** identifies a specific testable limitation. **Complexity risk** identifies duplicated work or policy that warrants a simplification experiment. None of these ratings certify untested production behavior.

The entries describe observed implementation and tests. Big-O bounds describe the stated operation under conventional data structure assumptions. Database plans, allocation, I/O and serialization can dominate. Test names identify existing coverage, while the [implementation record](IMPLEMENTATION.md) identify what actually ran.

## Coverage

| System | Review |
| --- | --- |
| Unified dependency engine (UDE), capability model (UCM), workspace (UWS), theme (UTE), application compilation | [Dock](SUBSYSTEMS_DOCK.md) |
| Geometry, vector/SDF, rendering, text, UI host and presentation | [Dock](SUBSYSTEMS_DOCK.md) |
| Unified memory, runtime node graph (URNE), planning, requirements, evidence and reuse | [Backend](SUBSYSTEMS_BACKEND.md) |
| Provenance, persistence, retrieval, lifecycle and execution boundaries | [Backend](SUBSYSTEMS_BACKEND.md) |
| Native context analysis, prompt compiler, local memory, provenance, gateway and UI | [Host and audio](SUBSYSTEMS_HOST_AUDIO.md) |
| Cuivr synthesis, score analysis, scheduling, effects, transport and integration | [Host and audio](SUBSYSTEMS_HOST_AUDIO.md) |

The [adjacent review](ADJACENT.md) covers additional implementation families. The inventories include examples, tests, migrations, manifests and support code. A file may serve multiple subsystems. Shared data structures in the reports are conceptual connections and do not establish a shared implementation.
