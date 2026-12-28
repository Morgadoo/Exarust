## 1. Profiles and gallery

- [x] 1.1 Test the portable generator, garment rules and round trips without an installation.
- [x] 1.2 Render and check adult front/profile sheets, detail sheets and an indexed parameter list with the local installation.
- [x] 1.3 Document reuse, sampling limits and the Phase 3 milestone. Check the installation inventory with exa-tool when configured.
- [x] 1.4 Check per-character physics, scalp pins, settling and wind response on installed styles.
- [x] 1.5 Verify untextured morph references and dark hair under the same lighting.
- [x] 1.6 Remove the catalogue torso overlay, check the fitting surface and validate pigmented hair and close-ups.
- [x] 1.7 Update instructions and Phase 3, validate OpenSpec and run make check.

Verification: `make check` passed without installation data; 142 selected tests passed with the installation. A full unoptimized corpus run hit the terrain worker timeout. That test passed separately with the workspace's normal `exa_world` optimization.
