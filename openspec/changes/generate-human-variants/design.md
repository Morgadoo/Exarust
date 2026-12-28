## Context

The viewer already drives 18 bones with the clip and physical body described in [RSQ.md](../../../docs/formats/RSQ.md). Body edits precede skinning; a separate merge uses the same model for clothes.

## Goals / Non-Goals

Generate a reproducible identity while keeping bind poses, UVs and vertex indexing stable. Avoid changing the file format or the meaning of the two stored face words.

## Decisions

Apply bounded, symmetric displacements in head-relative coordinates to both eye and skin groups before mesh assembly. Use an independent random stream for the face. Keep the clothing fit cache independent of facial edits. Provide a sparse joint overlay using the active rig. Reuse compatible garment silhouettes and apply a new fabric treatment only on the requested preset. The facial controls and clothing style are original design choices. No binary analysis is required.

## Risks / Trade-offs

Check eye alignment and the neck seam at extreme values. Capture clothed standing and moving figures. A styled shirt and trousers cannot represent every modern cut.
