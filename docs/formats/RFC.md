# Chunk trees (`.rfc`): meshes, materials, levels

Status: **verified** for the container, scene node headers, static meshes
and material texture layers (`exa_formats::rfc`, `exa_formats::material`).
Level sections are still **observed** only. The original's writer (the
level export a save stores visited levels with) is **verified** by REA and
reproduced in `exa_formats::rfc_write` (Writing chunk trees, below).

Evidence: the reader in `Exanima.exe` 0.9.5 was examined with REA (Ghidra
12.1.4), and `cargo exa corpus meshes` decodes all **23 065** mesh records in
7 653 retail files with 0 failures. Sample exports (props, a door frame, a
chest, a weapon part) checked in a glTF viewer at real-world sizes.

## Container

```
u16 sanity   0xAFCF
u16 version  0x3D23 (retail); 0x3D21 on 3 meshes in Characters.rpk
chunk*       root chunks until end of file

chunk: u32 tag, u32 size, u8 payload[size]
```

Root chunks: `0xBA00` material list, `0x3D000000` scene node list, and in
level files `0x3DED` tile grid, `0xDBC0` local database (items, strings,
placement), `0x3DE10000` props, `0xCAC00001` characters, `0xEC00DC00`.
Unknown root chunks are skipped by size.

Counts follow two conventions: list chunks (`BA00`, `3D000000`) store the
count; counts inside a mesh store **count − 1**.

## Local database (`DBC0`)

Its sub-chunks are `0xDBDB` object records, `0xDBCD` the level's string
table and `0xDBCE` placed object instances (below). The string table has the
same layout as `objstrings.rdb` (`exa_formats::objstrings`); a table that
does not decode is reported (`Scene::local_string_error`) and the rest of
the database still loads, as the original's loader does. `0xDBC0` can also
be read on its own (`Scene::parse_database`), the original's database-only
entry point: it walks every root `0xDBC0` and takes only the `0xDBDB`
records and the `0xDBCD` strings.

## Material list (`BA00`)

`u32 count`, then `count` chunks (`BA01`): `name[16]` followed by a material
payload. The same payload is the value of an entry in an `.rml` library.

Payload: a 184-byte block of shading parameters, then 56-byte texture
layer records. Of the block, the colours, opacity, gloss, specular level,
render class, flags, kind, extra flags, displacement and opacity fall-off
are read for shading (`docs/RENDERING.md`), and two fields for physics
(REA on the original's material constructor and loader; corpus below). A
newly constructed material object, before any payload is loaded, has a 3 × 3
identity texture transform with a zero translation row (it is not part of
the record), the texture load word `0x700F0` (0xF0 and the `0x70000`
repeat-wrapping sampler bits) and a physical divisor of 1. The manager's
built-in `_Default` record is a full block: diffuse (0.5, 0.5, 0.5, 1),
specular (0.22, 0.22, 0.22, 1), opacity 1, glossiness 0.1, specular level 1,
class `0x100`, flags 7, kind 1, texture flags `0x70000`, no layers.

| off | field |
|---|---|
| `0xA4` | `f32` physical divisor: a rigid body on a node whose first mesh part has this material registers with its stored mobility divided by it; the loader reads 0 as 1 (the constructor's default) |
| `0xAC` | `char[4]` impact sound prefix (zero-padded); empty, the material name's first 3 characters stand in. The impact sound set is the prefix followed by `col` (`mtliron04` → `mtlcol`) |

Divisors of the first material of every body node: `Objects.rpk` 1 230
bodies, 1 (stored 0 or 1) ×1 144, 0.5 ×21 (cushions), 2 ×33 (`mtliron03`),
3 ×32 (`mtliron04`); `Objlib.rpk` 1 503 bodies, 1 ×1 297, 0.6 ×11 (wicker
`wkrtl01`), 0.8 ×2, 2 ×76, 3 ×102, 10 ×15 (`xaresdevbrass`): iron moves two
to three times less than wood. Most prefixes are empty; the others are
`stn`, `wdl`, `mth`, `MtlM`, `cer`, `clt`, `fls`, `wod`, `wkr`, ….

Texture layer records:

| off | field |
|---|---|
| 0 | `u32` slot flag |
| 4 | `u32` record length (56) |
| 8 | parameters (layer amount, tint, …) |
| 40 | `name[16]` texture entry, sometimes with `.rfi`/`.dds` |

| slot flag | role (from texture-name suffixes) | uses |
|---|---|---|
| `0x00020000` | diffuse (`d`) | 7 284 |
| `0x00200000` | normal (`n`) | 6 733 |
| `0x01000000` | gloss (`g`) | 4 771 |
| `0x00800000` | height (`h`) | 2 126 |
| `0x00040000` | specular (`s`) | 1 588 |
| `0x08000000` | ? (names without suffix) | 1 572 |
| `0x00100000` | reflection (`r`) | 1 237 |
| `0x00400000` | detail / second diffuse | 261 |
| `0x00080000` | emissive? | 44 |

7 639 of 7 648 payloads follow this layout; 9 material lists in level and set
files do not and are reported. 88 % of referenced texture names exist in the
retail packs; the rest are absent from the shipped data.

Materials are looked up by name in the material manager, which the game
loads from the libraries named in `Exanima.rfp` (`common`, `underworld0`,
`underworldb`), plus `humanbase.rml` for characters. A file's own list adds
a record only when the manager has no record of that name (REA on the
material-list handler), so a library material wins over a file's record of
the same name. Weapon parts carry no materials (their
look is generated by the weapon factories).

## Scene nodes (`3D000000`)

`u32 count`, then one chunk per node; the chunk tag is the node kind:
`0x3D03` mesh, `0x3D06` light, `0x3D0C` voxel light, `0x3D08` camera,
`0x3D0A` sector, anything else a plain node (`0x3D01`).

Header, shared by every kind:

```
char name[16]
u32  flags         top 20 bits stored; low 12 bits are a class id (0x89 for meshes)
u32  flags2        bit 23 (0x800000) the floor bit (the feet's Ground Query
                   and the barricade's floor cast meet only such meshes:
                   their node-word tests, REA; 875 mesh nodes in 0.9.5,
                   `exa-tool corpus floor-nodes`);
                   bit 31 is the deprecated fading flag (a mesh body's
                   reader replaces it by bit 24);
                   bits 28–30 (0x70000000) the camera cut-away kind of a
                   mesh with bit 29: 0x2… segment, 0x3… sphere only,
                   0x6… overhead; bit 24 (0x01000000) carries the mark to
                   the parent, bit 25 (0x02000000) to the mesh children,
                   bit 27 (0x08000000) fades all the way (REA; Objlib 142
                   and Resource 38 candidates, none with bit 27,
                   `exa_world` test `shipped_cut_away_candidates`;
                   docs/RENDERING.md, Cut-away fade)
u32  instance      1-based index of the node that owns this one (0: its own);
                   non-zero nodes store no body or sub-chunks
u32  parent        1-based index into the node list; 0 = root
f32  matrix[12]    3x4 row-major: three rotation rows, then translation (cm)
f32  extent[3]      the box's half extents (cm, node space)
f32  centre[3]      the box's and the sphere's centre
f32  radius
u32  ?
```

Two `flags` bits ask the importer's finalise pass to hide a node's tree:
`0x100000` hides every light node (class `flags & 0x5f == 5`) under it, and
`0x200000` hides light and fire (`0x3DD0E002`) nodes once the level's
daylight scale is above the engine's stored f32 `0.12` (strict; exactly
`0.12` and NaN leave them shown). The hidden state is bit `2` of `flags2`.
Every other `flags & 0x300000` value matches neither rule. The pass reads
only the roots of the load's node list (a parent index below 1 or past the
count); a rule on a node under another is not read. No shipped model node
carries either bit; they reach a node from a prop's placement flags (below).
Exarust resolves the rules when it spawns a model (each node's root's
flags); `Scene::apply_visibility_flags` is the same walk over a parsed
file.

The box is the mesh's vertex bounds: for every one of the 103 plain weapon
models of `Objects.rpk`, centre.y + extent.y is the highest vertex to
0.05 cm. The original keeps centre and half extents on the node and
measures weapons by them (`OTHER.md`, Weapon record).

The body depends on the kind (a mesh's below; a light's 40 bytes, 8 more
for a spot and 16 more under its body flags `0x30000`; a voxel light's 32;
a camera's 8: the 1-based index of the node its view follows and one word;
none for a sector or a plain node); after it come optional sub-chunks, for
every node that stores data, whatever its kind (an instance stores none):
`0x3AC1` keyframe track, `0x3D0CEC04`, `0x3D0CEC05` GI points,
`0x3DD0B001` rigid body, `0x3DD0C001` cloth marker, `0xEDC0C589` morph
blob, and on plain nodes the emitter records (`0x3DD0E002` fire,
`0x3DD0E004` level portal: `_PortalPrt` in `uwportal01`, size 100; the
game replaces it with the portal's spark system and blue light). The original reads them in one loop after the body of any
kind (REA on the node reader); walking them after every kind's body ends
exactly at each node's end in every chunk tree of the installed packs.
A fire marker's four-byte float is its size, read unchanged; its import
turns the marker into a fire only while the scene's fire flag (bit
`0x10000`) is set, suppresses the host mesh's own emissive (its first
part's material gains the emissive-off flag and both emissive scales go to
zero) and copies one float field of the marker node (not traced) to the fire node
(`exa_world::fire::import_marker`). Exarust reads the GI points of meshes,
the rigid body
(`Node::rigid_body`, below), the cloth marker (`Node::cloth_marker`) and
the keyframe tracks (`Node::key_tracks`) after any kind's body, and a
mesh's morph set (`Node::morph`, below); the others are skipped for now.
The header's instance word is kept as `Node::instance`; it names the node
whose data an instance node reuses (the original links instanced nodes to
that owner when it finishes the file). An instance stores no body of its
own: it draws its owner's mesh (or light, or emitter) at its own transform
and parent. 1 301 such nodes ship, for example exanima02's tied beams and
exanima08's fireplaces; `Scene::mesh_of` resolves a chain of instances to
the first stored mesh, and the model builder copies the owner's parts, GI
points, lights and emitters onto the instance's node. Unknown root chunks and unknown
sub-chunk tags are kept as tags (`Scene::unknown_chunks`,
`Node::unknown_sub_chunks`): the original hands them to callbacks and skips
them. Shipped, by node kind: on meshes 10 729 GI point
sets, 874 `0x3D0CEC04`, 2 782 rigid bodies, 17 cloth markers, 2 morph
blobs and one keyframe track; on plain nodes 28 fires and one
`0x3DD0E004`; nothing after lights and voxel lights. Every rigid body and
cloth marker sits on a mesh node.

## Mesh body (`3D03`)

```
u32 render_flags              only when version > 0x3D21: the node's render word
u32 streams - 1
stream × streams:
  u32 id                      low 16 bits are the key used by index maps
  u32 format                  bits 16..23: F3 vec3, F2 vec2, B4 rgba8, A4 skin
  u32 count - 1
  element[count]
chunk 0x3DC0 topology:
  u32 ?
  u32 vertices - 1            unified vertex count V
  u32 groups - 1
  group × groups: u32 ?, u32 first_vertex, u32 last_vertex, char material[16]
  u32 maps - 1
  map × maps: u32 key, index[V]          u16 when V < 65535, else u32
  chunk 0x3DC1 triangles (optional):
    u32 ?
    u32 triangles - 1
    index[3 × triangles]                  into unified vertices
    per group: u32 first_triangle, u32 last_triangle   (empty group: last = first - 1)
    sub-chunks: 0x3DC2 u8[triangles] edge bits, 0x3DC3 u32[triangles] flags
```

`0x3DC3` holds each triangle's render/skin flags: seam classes in the high
byte and boundary-edge markers in byte 2 ([RSQ.md](RSQ.md), Skinning).
`0x3DC2` holds one byte per triangle whose bits 3–5 name corners the apparel
seam builder leaves out.

The render flags are copied onto the original's mesh node as the body is
read (REA on the mesh-body reader: a chunk version of at least 0x3D22 reads
the word into the node's render word). Bits 16–18 are the node's
shadow-bias level, which sets its shadow depth scales
([RENDERING.md](../RENDERING.md), Lights, Filter); bit 19 (`0x80000`)
switches to the inflated variant. In the shipped packs 19 748 meshes store
level 0, 378 level 1, 2 761 level 2, 174 level 3 and 3 level 4; one mesh
(`Objlib/pvmtrna03 a06`, `Pave03Brk`) sets bit 19. No mesh sets `0x800`
(the shadow pass's cull-front bit); 38 set `0x1000`. Counted by
`exa-tool corpus render-words`.

Render bit `0x400000` marks a skinned linked-body object (REA on the
importer's finalise pass and the skin builder). A root mesh with it that owns
its data is built into a `_SKIN` mesh: the builder sets `0x800000` on the
root, numbers the bones in its walk (the root 1; at each node its class
`0x89` children with `0x400000` but not `0x800000`, in child order, before
entering them), gives each member `flags2` `0xC0008` over its `0x30000` bits
(its own draw skipped, its parts' cast cleared), appends every member into
the new mesh and runs the vertex-cache conversion on it. A member's weights
are its stored skin stream (`0x02A41000`), whose bone numbers are the walk's;
a member without one gets the automatic seam weights. The skin follows the
members' node frames, which their linked bodies move. Shipped: 22 objects
with 105 members (Objlib 20: the sack, four mattresses, fifteen hanging
growths; Objects: `flail a01`, `flailogrea01`), every member with a stream.

| stream id | format word | content | count |
|---|---|---|---:|
| `0x00000001` | `0x00F30001` | positions | 23 065 |
| `0x00000010` | `0x00F20010` | texture coordinates | 23 064 |
| `0x04000001` | `0x02B40100` | RGBA8 vertex colour (channel order unverified) | 2 708 |
| `0x04000001` | `0x02A41000` | skin: 4 × u32 bone, 4 × f32 weight | 113 |

Index maps link each unified vertex to an element of every stream whose id
has the same low 16 bits: key `…0001` → positions (and the colour/skin
streams), `…0010` → texture coordinates. Key `0x0002` has no stream: it
groups vertices for normal smoothing. Normals are not stored. The original
builds them per smoothing group: every face's unit normal (its edge cross
product times the processor's reciprocal square root estimate) is added at
each corner, weighted by the corner's angle from the arc-cosine
approximation `√(1 − c)·(1.571 − 0.1945c + 0.111c² − 0.111c³)` of the
cosine c between the corner's two edges (0 when the product of their
squared lengths is not above `0x33FFFFD7`, or c ≥ 1), and the sum is
normalised. Exarust converts both edge vectors back to centimetres for
the angle calculation: the length product has units of cm⁴. Applying
the same cutoff in metres left 222 of the base female head's 606 normals
pointing straight up. `human_face_normals_survive_small_triangles` checks
both body variants at three builds. With triangle flags, a face carrying `0x10000` counts only for
a group no face without it has reached. The faces are walked in the
original's incidence order: per position element, the corners last face
first and each face's corners last first, the list then cut into
smoothing-key runs in place (the first remaining corner opens a run and
each later corner with its key is swapped into the run's next slot, which
can reorder a second key's corners). Established by REA on the normal
builder and its corner-angle helper; Exarust computes them the same way
(`exa_formats::rfc`). The cloth pass rebuilds them more cheaply: each
smoothing group's normal is the unweighted sum of its faces' unit normals
(the first face sets it, the rest are added), normalised
(`Mesh::recompute_flat_normals`).

Each triangle also keeps a face record for the mesh's queries: the unit
normal, the plane offset `normal · corner0`, the three corners, the first
edge's squared length and one reciprocal square root's reciprocal of the
squared area (`1/(|e1|²|e2|² − (e1·e2)²)`). From it the original answers a
point's barycentric weights (drop the point onto the plane, express it in
the two edges, scale by the stored area reciprocal), the closest point on
the triangle (the interior projection, then the edge and corner regions,
with weights clamped to 0…1 by `<=` compares), a one-sided ray hit (the signed
volumes of the ray against the two edges; the ray must run against the
normal and the denominator must reach 1.19e-7), a sphere's push-out (from
the centre to the closest point, lengthened to the radius, or along the
normal when the centre is on the triangle), a swept sphere's first touch
(the centre placed one radius in front of the plane, the closest point
there, and the distance from the sweep's start
`closest·d − start·d − √(r² − p²)`; a sweep that grazes the plane uses its
end; the travel and the best hit are one field, so a mesh walk shortens the
sweep to each accepted hit) and a point's distance to the nearest face of a reach (the plane
distance within the reach and the squared distance under the reach's square
less the epsilon). The range rejections are "below"/"above" compares that a
NaN passes; only the final distance checks (`0 < t < best`, the sweep's
perpendicular gap) reject one. `exa_formats::rfc::Face` and
`Mesh::{faces, ray_hit, ray_hit_inclusive, sphere_hit, swept_sphere_hit,
within_hit}` reproduce them; the collision solver still uses rapier, so only the mesh
class's rules are ported, not its kd-tree wiring or the callback forms of
the same tests.

Orientation: floor modules (`gefs_*`) lie at y = 0 with every horizontal face
pointing +Y under right-handed, counter-clockwise winding, and floor modules
are 300 × 300 units. Geometry is therefore centimetres, right-handed, Y-up,
CCW fronts, the same as glTF after scaling by 0.01. Mirroring relative to the
running game has not been checked yet.

Level geometry faces outward, floors up (`exa-tool corpus winding`: the 29
levels' own meshes and 79 935 props in the world, the 1 619 pieces of the 36
grid sets they use in the piece frame, as Exarust builds its one-sided level
colliders). Of the near-horizontal (|n.y| > 0.7) grid-floor triangles (floor
sets and `+F…` strips), 98.6 % face +Y; the downward rest are the undersides
of grates, pit lips and trim strips, except `gews_ubb02` `+TCD23.200`'s strip
`+FTC00.210`: 50 triangles, all facing down (the trim selection of the grid
builder places it once, in `exanima08`). Over walls, level meshes and props
62.7 % of 21.2 M face up and 90.6 % of the downward ones are the bottoms of
solids (the first face of the object above them faces up); open downward faces
below 2 m are 2.7 %, mostly rock overhangs and foliage. Ceiling pieces (`+R…`)
are black caps facing up (80.6 % of their horizontal area), not downward
ceilings. No node and no prop placement is mirrored (negative determinant).
`_null` groups (254 229 triangles, half of the horizontal ones up) are never
drawn. Exarust builds a static mesh's `_null` groups as pick-only colliders
the cursor's pick meets and nothing collides with (the arena hub's shop
counter node holds only a `_null` box, the only thing a click on it can
hit); skinned meshes' `_null` seams are not built.

Textures pair with texture coordinates unchanged when images keep their
stored (bottom-up) row order.

**Vertex colours.** 2 708 meshes of the installed packs carry the RGBA8
colour stream (2 431 358 vertices): none in the character packs, 298 in
`Objects`, 2 044 in `Objlib` and 366 in `Resource` (`exa-tool corpus
colours`). The original's GPU build copies a group's colour channel into its
vertex buffer when the group's flag asks for it, and fills white where the
group has none. Only the dirt modes of a material read the stream (mode 4
is wound blood, [RENDERING.md](../RENDERING.md), Blood; modes 1–3 are not
shaded yet). The meshes with a stream that draw a material with a dirt mode
number 859 (166 in `Objects`, 596 in `Objlib`, 97 in `Resource`; none with
mode 4), so Exarust keeps
the stream in `Mesh::colors` and does not upload it: it would cost 16 bytes
a vertex (`Float32x4`; Bevy has no byte colour attribute) and a pipeline
variant for no change in the picture. Dirt modes 1–3 will need the upload.

**Per-mesh render state.** Besides the shadow-bias level, the render word's
bit `0x800` selects which faces the shadow depth pass culls (REA on the
original's two shadow-pass draw routines, the only readers of the bit): set,
the front faces (the GL front-face cull mode); clear, the back faces. The
colour pass ignores it. No shipped mesh sets it; Exarust keeps it as
`Mesh::shadow_cull_front` and draws no mesh with it. Bit `0x1000` (12 meshes at level 0, 22 at level 1,
4 at level 2; mostly character body parts) has no identified meaning in this
unit.

Bit `0x100` queues the node for the navigation grid's refresh: a mesh node
registered in a simulation sector with it has its box marked dirty on the
pathfinder (REA on the sector's registration walk and body insertion, the
only readers on a node; [NAVIGATION.md](../NAVIGATION.md), The refresh in
play). 1536 shipped meshes set it, the movable props (doors, gates,
cabinets, pots, amphorae): `exa-tool corpus render-words` lists them.

## Editable meshes

Status: **verified** by REA on the original's mesh-smoothing unit, its mesh
tools (render-form conversion, smoothing groups, welding, vertex-cache
order) and the mesh helpers that revert a mesh to editable form;
implemented in `exa_assets::mesh_edit`, `mesh_weld`, `mesh_smooth` and
`vertex_cache` and checked on synthetic meshes (`cargo test -p exa_assets`;
`shipped_hair_smooths`, run with `--ignored` and the game installed,
smooths every mesh of `CharExt.rpk`).

The stored body is the render form. To edit a mesh the original turns every
index map into a channel holding one element per triangle corner (a channel
keeps its map's key: `0x10001` positions, `0x10010` texture coordinates, `0x2`
smoothing). Streams keep their elements. A stream id with bit `0x4000000`
(the colour and skin streams) shares its channel with the first stream on
it; format bits `0xF0` (texture coordinates) mark an interpolated stream,
and a channel key without them is subdivided by index only. A generic-format
mesh indexes each corner through a reference list (`element = channel[refs[
corner]]`) before the incidence is built; Exarust's decoded meshes store the
element directly, and the indirect builder is kept for a generic import.

**Assembly.** The original appends one mesh to another (`RF_Mesh`'s merge;
REA, read against the disassembly): groups whose material the destination
already has (the shared material record) add the part's face count, a new
group is made otherwise, and the appended faces take the next face numbers
with their group in a face → group map. The part's position stream is placed
by the rigid `destination⁻¹ · source` (the transposed turn and turned,
negated origin; points placed as `(x·r0 + y·r1) + (z·r2 + t)`); the normal
stream (low key 2) is skipped and every other stream is copied as it is. Each stream is joined to the
destination's stream with the same whole format word, made when the
destination lacks it, and each channel by its low key; a channel's entries
are offset by the largest element count the destination has over the streams
that share it, so a part's positions, colours and weights all start at the
same element. A gap between the destination's count and that offset is
filled with zero (255 for the colour stream). Face flags missing on a side
join as 1, edge bits as 7; the source's smoothing channel is dropped and the
destination's grows with zeros, since the regroup and render conversion
rebuild it. `merge_editable` reproduces this on the editable form and
`regroup_by_material` then gathers every group's faces into one run,
permuting the channels (bar smoothing), the face flags, edge bits and extras
with them; `EditMesh::duplicate` is the original's mesh copy, which owns
every array. `Mesh::merge` remains the render-form shortcut: vertices and
triangles are appended and regrouped by material, texture coordinates join
as above, the part's missing colours and weights are filled white and zero
(a render-form choice where the original reads past the channel), and the
smoothing keys are shifted apart because the render form's keys name a
position's normal group, not the editable form's bit masks. GI points belong
to the node and are not merged. Exarust keeps a loaded level's parts as
separate Bevy meshes, which Bevy's batching draws together, so the assembly
is a library rule with tests rather than a load-time step.

- **Incidence.** Each position element lists its corners, the last corner
  of the mesh first (the corners hang in a ring after the element's head).
- **Smoothing groups.** With triangle flags (`0x3DC3`), their low 16 bits are
  smoothing-group bits. At each position element, a seed corner's bits are
  merged with every corner's bits that share one, until nothing grows; the
  corners sharing a bit with the result form a group, moved together in
  the incidence (swapped into place, keeping their order), and the next
  remaining corner seeds the next group. A face without bits is a group of
  its own. Without flags the smoothing channel's values group the corners.
- **Render form.** The groups are split by material group, then, in
  groups whose material has a texture (any slot but the reflection map),
  by texture coordinate element, and in groups with a normal map by the
  winding of the face's texture (mirrored when
  (c.v − a.v)(b.u − a.u) − (c.u − a.u)(b.v − a.v) < 0, from the last
  texture stream). Each run is a unified vertex, numbered group by group
  and run by run; the smoothing map is rewritten with the group numbers.
- **Vertex-cache order** (skipped with render flag `0x2000000` or fewer than
  two faces). Group by group the faces are drawn greedily: the next is the
  unprocessed face with the highest score sum, else the head of the group's
  list sorted (merge sort, ties in order) by the starting scores. A vertex
  scores 2·n^−½ for its n remaining faces, plus 0.75 for the three newest
  places of a 32-entry cache and (1 − (k − 3)/29)^1.5 for place k after them;
  both curves are the original's fast logarithm and exponential
  (polynomials on the float bits). Render flag `0x1000000` then sorts each
  group's faces by their flags' low 28 bits (middle-pivot quicksort).
  Vertices are renumbered by first use; per-face flags and edge bits move
  with their faces.
- **Welding.** Each stream that owns its channel sorts its elements by the
  first component (middle-pivot quicksort) and merges a later element into
  an earlier live one when their squared distance is under 0.0001 cm²
  (positions) or 1e-9 (texture coordinates); the scan for one element
  stops at the first later element out of reach whose key passes its own
  by 0.01 cm or 0.001. The merged element's ring is spliced after the
  survivor's ring, its corners become the survivor's, and the survivors
  renumber from zero in their old order. Streams sharing the channel take
  the new count, their element values moving to the new numbers; the
  character pass folds a welded-away position's four skin influences into
  its survivor (a bone already there keeps the larger weight, the rest
  fill its free slots, and every element with two or more influences is
  divided by their sum). A fixed stream (format bit `0x1000000`) is not
  welded but still compacted.
- **Winding flip.** Every channel swaps the first and third element of each
  corner triple, reversing every face; the stream values stay.

### Subdivision

The original's MeshSmooth (Loop subdivision, sharpness 0 in every use;
the character-creation scene smooths the hair it shows, a debug command a
whole scene) refuses a mesh whose faces ×4 would pass 65 535 (its face
field holds the last face's index and the check adds one back): 16 383
faces still divide and 16 384 do not. A refused mesh is not subdivided,
but its bounds are still refitted and it is still converted to render
form.

1. Rebuild the smoothing channel from the triangle flags (when there are
   flags and no smoothing groups were worked out before); it goes last.
2. **Creases.** Each edge is visited from its first face. Its corners are
   the face's and those of every face found across it (the other way round,
   or the same way round on a flipped neighbour). The edge is smooth when
   every corner has a partner whose smoothing groups at the two ends are
   its own swapped; otherwise all of them mark it a crease and both ends
   count a crease. An edge with one face is a crease. A point's weight is
   the sharpness on fewer than three creases, else 1.
3. **Edge points**, appended in face and edge order (an edge's first face
   makes it): crease edges, and edges between two points on three or more
   creases, take a + (b − a)/2; others (3 + w_a)/8·a + (3 + w_b)/8·b plus
   (2 − w_a − w_b)/8 of the opposite points shared out.
4. Channels without values get a new index per edge, shared by faces
   agreeing on both ends.
5. **Texture coordinates**, per interpolated stream: seams are the position
   creases plus edges with one face or whose faces disagree on the
   coordinate at either end. Edge points as above inside each coordinate
   island; when the two opposite coordinates lie on the same side of the
   edge the texture folds there: the edge becomes a seam and takes the mean
   opposite coordinate projected onto it instead. The projection's
   direction is the edge's coordinate difference over its length, with no
   guard: a zero-length texture edge (the shipped `HULA03_O` hair has one)
   divides by √0 and makes the fold test's product NaN. The test is an
   ordered "greater than zero", so NaN takes the plain branch and the edge
   point stays finite.
6. Streams sharing a channel take its new count; colours become white.
7. **Texture vertex points.** A point's coordinates are its first corner's
   and, if different, its last corner's (the original's scan keeps only the
   last match). On fewer than two seams a coordinate keeps 1 − β(1 − w) of
   itself and shares β(1 − w) among its faces' previous corners (β = 3/8,
   3/16 with three faces); on two it goes (1 + w)/2 of the way to itself from
   the mean of its two seam edge points; else it stays. A coordinate already
   moved for another point that now lands more than 1e-3 away is split off.
8. **Position vertex points**: the same rules with the position creases;
   three or more creases keep the point.
9. Every face becomes its three corner faces then its middle one, group by
   group. Triangle flags are copied to the four; edge bits too, the middle
   face's turned by one edge ((b & 3) << 1 | b >> 2 & 1).

Afterwards the node's box and sphere are refitted from every position: the
box's centre, half extents of at least 0.001 cm, and the farthest position.

## Rigid body (`3DD0B001`)

Status: **verified** (REA on the original's reader and writer of the chunk;
every body of every pack decodes). A mesh node carrying this sub-chunk
becomes a four-particle rigid body in the original: a plain body, or a
door, lever or push surface when the object database record that placed
the model says so (`OTHER.md`, Door and operative sections). Exarust decodes
it into `rigid_body::RigidBody` (lengths in metres).

```
u32  class          0x10000000 on every body; 0x400, 0x8000, 0x8 on some
f32  mobility       how easily it moves (larger moves more)
f32  rest[4][3]     the particles' rest points (cm, node space)
f32  masses[4]      point masses: 4 / the centre of mass's barycentric weight
f32  friction       0.75 in every shipped body; skipped by the reader
f32  1.0, u32 0, u32 group mask, u32 ?   skipped by the reader
then sub-chunks (u32 tag, u32 size, payload) to the end:
  0xCD00  u32 0, u32 count, count × f32[4]  spheres: centre (cm), radius (cm)
  0xDDB0  u32 count, count × link
  0xDDB3  u32 count, count × sound slot
link:  u32 flags, f32 on_body[3], f32 on_parent[3] (cm), f32 slack, f32 strength,
       f32 smoothing, and f32 axis[3] (cm) when flags & 4 (a slider)
sound slot: u32 id, f32 point[3] (cm), char sound[16], f32 volume, f32 pitch
```

The original ignores the stored friction (bodies keep 0.75) and forces the
group mask to 0. It divides the mobility by the physical divisor of the
node's first mesh part's material when it registers the body (Material
list, `0xA4`).

**Registration** (REA on the original's registration, its sector walk and
the body set-up; Exarust: `exa_physics::body::Ragdoll::rigid`,
`exa_world::bodies`). A node whose body is not marked static (node flag
`0x80000`: a level's own node can store it, as `arenao1`'s tavern table
does with flags `0x8090089`; a prop placed static sets it on all its
nodes; `rfc::Node::is_static`) registers when its level loads, with its
body children (a body under a plain node under a body never registers),
and its whole subtree stops being level collision. It registers **asleep** (sleep countdown 0) with its four
particles at the node's world matrix × the rest points, at rest. Gravity
acts on particle i by the share wᵢ = 4/mᵢ, scaled so the shares sum to 4
(mᵢ the stored point masses): gravity acts at the centre of mass. The
spheres meet the level with friction 0.75, and other bodies' parts through
the pairs ([RSQ.md](RSQ.md), contacts between bodies): its contact mobility
is its mobility, its group masks come from its tree (a child never meets
its parent), it is in no layer. Exarust keeps its meshes as stand-ins for
the character capsules, which no body meets. A body whose parent node has a
body is an articulated child: its links join it to the parent's body (the
parent point plus the node's local translation; only flag 8 kept, so a
slider becomes plain slack of its stored value), then a pivot from its
origin to that translation (slack 0, strength 1), every correction shared
m/(m + m_parent) by the two mobilities. A root body with links hangs from
the world and never meets the level. The body scale stays 1: body props
are placed with unit matrices (to 1 %). A body below −50 m is removed with
its node. Node flag `0x800000` would freeze a body (mobility 0); no
shipped body carries it.

Level counts (`exa_world::bodies` corpus test): `exanima01` registers
4 874 body trees of 6 198 bodies (props, placed objects, its own model);
283 of the trees hang from the world (the 109 hinged door leaves, 40 lever
arms and 12 push surfaces among them), 37 sliding door leaves stay static,
492 belong to props placed static. `arenao1`: 20 register,
3 hang, 68 are static props, and its own model's tavern table is a node
marked static (exanima01's six tables are not). Exarust registers the free
and hung trees (a root body's stored links become world links, with an
origin pivot unless the first is a slider; a root's slider keeps its travel
as slack, which the slider law's fraction divides by squared) and, with
their rules, exanima01's 109 hinged door leaves, 40 lever arms and 12 push
surfaces; its 37 sliding door leaves stay static unless asked for
(`exa_world::bodies::MechanismBodies`).

**Links.** A root body's links hold it to its parent node (world links:
hinges, axles, slider rails); a child body's links hold it to its parent's
body (a chain's links, a knocker on a door). Slack is the free distance
before the link pulls, 0 for a pin. **A slider stores its travel squared**:
every one of the 33 slider links shipped (11 bodies: buttons 7 cm, pressure
plates 4 cm, the portcullises 170 and 190 cm, a flood gate 252.4 cm, secret
doors and shelves) has slack = |axis|², so `BodyLink::slack` holds the
square root, the travel; the original divides a slider's projected offset
by the stored value to get the fraction travelled. Flags 2 and `0x10000`
also appear (54 and 45 links): when it registers the body the original
clears `0x10000` on a root body's links and keeps only 8 (then sets
`0x10000`) on a child body's.

**Sound slots** are scrape and roll loops played while the slot's point
moves; only the two flails of `Objects.rpk` carry one (`ChnAMov`,
volume 0.5, pitch 1). Exarust attaches each shipped slot to its stored part as a `body::ScrapeSource` when the body registers; the events are not played yet because `exa_audio` has no body hookup.

Corpus (`exa-tool corpus bodies`): `Objects.rpk` 1 163 of 1 253 models carry
a body (1 230 bodies: class words `0x10000000` 564, `0x10000400` 600,
`0x10008000` 39, `0x10008400` 19, `0x10008408` 8; 1 to 7 839 spheres of
0.96–41 cm; mobility 0.0053 to 316, median 1.83). 69 models carry links: 65
hang from the world (doors, gates, portcullises, levers, buttons, plates,
the hanging brazier, wall lamps, the resonance devices), and two flails and
two scales only link child bodies. `Objlib.rpk` has 1 503 bodies in 1 293
models (89 with links), `Characters.rpk` 12, `Resource.rpk` 37.

Examples: `door uw01a` swings on a top hinge pin at 242.9 cm and a stop of
134.04 cm slack (1 899 spheres, mobility 0.016), with a knocker as a child
body; `lever a01` turns on two axle pins at x = ±15 cm, its arm point at
40 cm held with 33.81 cm of slack; `brazierhang01` hangs by a chain of six
links (6.84 cm of slack each, the first a world link).

## Cloth marker (`3DD0C001`)

One word (0 in every shipped file) after a mesh body. The original gives
the node a cloth controller with its built-in cloth parameters when the
scene the node is loaded into carries flag `0x10000`, which the game's
scene gets when it is created (REA on the chunk's handler and the game
scene's set-up); elsewhere the marker is ignored. Shipped: the two meshes
of each of the six long hair models in `CharExt.rpk` (`hair hula01…05`,
`hair husa02`), four banners in `Objlib.rpk` (`bannerubma01`, `mawbanner01`,
`uw01_banner01`, `uw01_banner02`) and the wraith's robe in
`wraithhabase.rfc`. Exarust reads the marker (`Node::cloth_marker`) and
applies the scene gate (`rfc::cloth_import`); a marked node's mesh becomes
a simulated cloth (`exa_world::cloth`): a particle per vertex, the triangle
edges as structural links and the two vertices opposite a shared edge as
bend links, pinned at the mesh's rest points (the loose 0.1 weight; the
pin rule is a labelled guess because the shipped cloth meshes carry no skin
weights), stepped at the body's 83 Hz with gravity.

## Keyframe tracks (`3AC1`)

Status: **verified** (REA on the node reader, the track's clock and curve,
the scene's playing list and the object use that starts it; every chunk
tree of every pack, nested packs included, parses). A position track the
original plays on the node's translation:

```
u32  ?              0x3AE2 in the one shipped track; skipped
u32  mode           0 free, 1 once, 2 reverse, 3 loop (any other: free)
f32  duration       seconds
u32  last           index of the last key
key × (last + 1):
  f32 time          seconds
  f32 position[3]   cm: the node's translation in its parent's space
```

Bytes after the keys are skipped with the chunk. A node may carry several
(the original appends each to the node's list).

**Playing.** Nothing plays a track until it is started. The original
starts every track of an object's nodes (the object's root and every
node under it) when the player uses the object: the use of an operative
object of class 0 (the secret switch's class) whose state allows it
starts them, plays its sound and signals its target (after 2.1 s for
kind 1). A start adds each track that is not already playing to the
scene's playing list with the frame clock's time (ms), then swaps its
mode between once and reverse, so a second use plays it back the other
way; a start while it plays does nothing. Every frame each playing track
turns `t = (now − start)/1000` s into a curve time: free as it is; once
min(t, duration), ending at the duration; reverse duration − t, ending
at 0; loop t − ⌊t/duration⌋·duration (a zero duration runs on as free).
The node's translation is set to the curve's position there; a track
that ends leaves the list and its node where it stopped. The clock is
the engine's frame clock (ms of the system timer less the time it skips),
not the 12 ms body-tick clock.

**Curve.** Up to the first key's time the first key's position, from the
last key's time on the last key's; in between, with keys i − 1 and i the
first key at or past t and the one before it, s = (t − tᵢ₋₁)/(tᵢ − tᵢ₋₁)
and the cubic Hermite basis:

```
p = pᵢ₋₁·(2s³ − 3s² + 1) + pᵢ·(3s² − 2s³) + m₀·(s³ − 2s² + s) + m₁·(s³ − s²)
m₀ = 0                                             first segment (i = 1)
m₀ = (pᵢ − pᵢ₋₂)·(tᵢ − tᵢ₋₁)/(tᵢ − tᵢ₋₂)           otherwise
m₁ = (pᵢ₊₁ − pᵢ₋₁)·(tᵢ − tᵢ₋₁)/(tᵢ₊₁ − tᵢ₋₁)       before the last key
m₁ = pᵢ − pᵢ₋₁                                     last segment
```

So the curve leaves its first key with no slope and arrives at its last
along the last chord: not symmetric. A time that is not a number fails
every ordered compare of the original, so it takes neither end and brackets
no key: the node stays as it is. The last key's time is the track's
duration.

The original's other key controller, the linear one, is never built by a
stored chunk; it evaluates the same clamped range with the straight chord
between the bracketing keys (`KeyTrack::linear_position_at`).

**Shipped.** One track in all the data (`exa-tool corpus tracks`): the
brick of the secret switch (`Objects.rpk` `uwa01 brkswtch`, node `Box001`
under the root `Plane001`, both at the origin; the "Secret Swt Brk"
object, operative class 0 kind 1), mode once, 3 s, keys (0 s, 0 cm),
(1 s, z −5 cm), (2 s, z −5 cm), (3 s, 0 cm): used, the brick sinks 5 cm
into the wall and comes back out over 3 s (−2.19 cm at 0.5 s, −5.63 cm at
1.5 s, −2.81 cm at 2.5 s). The first use plays it in reverse, which the
symmetric keys hide. `exanima03` places the switch in its own database at
(−40.65, 1.93, 83.29) m. The original's other key controller (linear
positions) is never built. Exarust decodes the tracks
(`exa_formats::key_track`, `Node::key_tracks`), and `exa_anim::tracks`
plays them on the node entities `exa_world` spawns; nothing uses objects
yet, so F7 starts every track of the level (`docs/DEBUGGING.md`).

## Morph sets (`EDC0C589`)

Status: **verified** (REA on the race loader, the set's reader, the
character builder's physique pass and the transfer to parts and apparel;
both shipped sets decode). A race's `<stem>morph.rfc` (`humanmorph.rfc`,
and an identical `ancientmorph.rfc`; no other race has one) holds a body
mesh `/00Male_Ba` (2 286 position elements, placed at (0, 102.98, 0) cm,
unturned: where `humanbase.rfc` puts its pelvis) and 18 plain nodes; the
mesh carries the set after its body:

```
i32  n                    landmarks (18)
f32  landmark[n][3]       cm, the body's space: bone k + 1's origin (pelvis at 0)
f32  base[V][3]           cm: each element of the mesh's position stream
i32  t                    targets (11)
target × t:
  f32 landmark[n][3]      cm: how far each landmark moves at weight 1
  f32 position[V][3]      cm: how far each position moves at weight 1
```

V is the mesh's position-stream count; the chunk ends with the last
target. The race loader takes the set of the file's first root; only
when that root has none does it fall back to the first mesh node carrying
a set anywhere in its scene, else to a set built from numbered nodes.
Both shipped files carry the set on their first root, so the fallback is
never reached. Target roles from their offsets: 0, 2, 3 and 1 the physique
picker's corners (1 broadens hips and shoulders by up to 11.6 cm), 4 age
(a stoop), 5 female (narrower shoulders), 6 its feral extra, 10 height
(the body comes down onto its feet: pelvis 11.20 cm, knees 6.21, head
13.59, feet 0; the standing pelvis's 11.25 cm per unit of height), 7–9
unweighed by a record. `exa-tool morphs` prints both sets.

**Weights** (the builder's physique pass, every target first 0; the
record's height h is kept in −1…1, age a and feral level m in 0…1): x, y
= the two physique values kept in 0…1 (NaN, which the original lets
through, reads 0 in Exarust); x > ½ → ½ + 0.8·(x
− ½); x > 0 → 0.9·x + 0.05·(1 − h); f = 1.5, or 2x + ½ below ½; x −=
¼·m². The picker (only into a set of more than three), y′ = 1 − y: x > ½
→ u = 2x − 1, w1 = (1 − ¼y′)·u, w2 = (1 − ½u)·y′, w0 = w3 = 0; else u =
2x, w0 = (1 − y′)(1 − u), w2 = u·y′, w3 = (1 − u)·y′. Female: w5 = 1, w6
+= ½·m²·f. Then w4 = (1 − 0.3·(w6 + w0))·a, w0 and w4 × (1 − 0.3a), w4 +=
½·m², w10 = h. Physique (½, 1) with h, a, m 0 weighs nothing; a new
record's (0, 0) weighs w3 = 1; past the corner (feral, x near 0) weights
reach 1.5. Over the 126 placed humans and ancients no record weighs
nothing (`exa-tool morphs --records`).

**Applying.** The race's base body parts, and each garment piece when a
character first wears it, get a set of their own from the body (the
transfer): each position element, taken into the body's space, finds the
nearest point of the body's surface within 10 cm and its barycentric
coordinates; its offset per target is that point's blend of the
triangle's offsets, less the offset of the landmark nearest the piece's
origin, turned into the piece's frame. Elements with no surface within
10 cm take, pass after pass, the inverse-distance mean of their
neighbours (each triangle corner's next corner) set before the pass;
those never reached keep minus the landmark's offset. An element's
neighbours are walked in the mesh's incidence as the load leaves it (its
last face first, each face's corners last first, split into smoothing-key
runs), which sets the float order of the mean and, in the skin branch
below, the slot order of the merged records. A garment's
pieces sit on the base body part of the bone their node names before
the transfer (their own file frames are the artist's layout). Every
`humanbase.rfc` element finds the surface; each part's nearest landmark
is its own bone's. Per character, positions = base, then
+ offsetₜ·wₜ added in place target by target (so `((base + d₀w₀) + d₁w₁)
+ …`, not the base plus a summed offset) over targets weighed at least
≈1.2e-7 (a NaN weight is applied), the piece's box and sphere refitted as
after any edit (half extents at least 1e-4 then 0.001 cm, the farthest
position's squared distance rooted above ≈1.2e-7 cm²), and each morphed
body part's origin moved the same way by its landmark's offsets, its translation recomputed in its
parent's moved frame (rotations kept; a node without a set ends the
walk). This runs before the limb bodies and the motion binder read the
nodes, so physique moves the joints and the links; the dressed mesh is
then skinned on the morphed shape with the morphed joints. Exarust
(`exa_formats::morph`, `exa_assets::morph`) does the same, recomputing
normals from the morphed shape.

**Body skin** (REA on the race loader, its merged-mesh walk, the record
copy and the transfer's skin branch, read against the assembly). For a
race whose look word has bit `0x4` (human, ancient, skeleton; only the
first two have a morph body), the loader merges every body part of the
base model (the mesh nodes in the first root's tree, depth first, whose
name starts with neither `#` nor `_`) into one mesh in the first root's
frame, welds it, and gives each base position of the set the 32-byte skin
record (four joints, four weights) of the nearest merged position (first
of equals). A garment piece whose render word has `0x200000` (2 694 of
the 4 001 mesh pieces in `Characters.rpk`) then takes its weights from
those records in the transfer instead of from its seams: each element
merges the records of its surface triangle's corners at their
barycentric weights (a weight below ≈1.2e-7, negatives included, merges
nothing; a merge adds to a joint already held or takes the next free slot
of four); elements off the body are cleared and filled from their
neighbours already set at 1/distance, not divided, pass after pass; every
record is normalised (negative weights to 0); then the corners of the
triangles whose flags have a `0xC00000` bit, in triangle and corner order,
are relaxed three times to half their own record plus half of each
neighbour's at 1/distance (read before the pass) and normalised again. The
skin builder then keeps that stream. The transfer runs for every garment
a character wears, whatever the physique, so a garment on a neutral body
takes the body's weights too. In the shipped data the morph mesh sits on
the pelvis's frame, every base position lies within 1.6 cm of its record's
position, every record has a joint, and no garment element is left
without one. Against the seam weights Exarust built before, the dominant
bone changes on 27 % (human) and 28 % (ancient) of those garments'
vertices (`body_skin::shipped_bodies_hand_their_skin_to_the_garments`).

**Controller** (`exa_assets::morph_controller`): setup, the nearest-point
update, the barycentric basis, the blends, the vertex apply and the start
that binds each owner vertex to its nearest control candidate. Evidence:
the retail controller's six methods (setup, nearest-point update, basis,
blends, vertex apply and start), reverse engineered from `Exanima.exe`;
their addresses are in the research notes.

## Light node (`3D06`)

Body after the node header: `u32 flags`, `f32 rgb[3]` (linear colour),
`u32 ?`, then five `f32`: a multiplier and an intensity whose product scales
the light (`0.1 × 60`, `1.0 × 1.3`), the radius in centimetres (630–1500),
and two unidentified values (`0`, `0.5`/`1.0`). When `flags2 & 0x300 == 0x200`
two more floats follow, and when `flags & 0x30000` is set (`0x10000`
flicker, `0x20000` fade), a skipped word and three floats: the flicker
amplitude, its speed and the share of the walk the parent mesh's emissive
takes (`exa_formats::rfc::LightAnimation`; established by reverse
engineering of the light body loader; a light without them keeps the
constructor's 0.1, 0.5 and 0.5). `exanima01` has 196 of these lights, all
with body flags 0; arenas have one or two.

A light falls off with distance only when its node's `flags2` has
`0x40000` and its radius is above zero (a NaN radius is not); otherwise it
reaches everywhere at full strength (`exa_formats::rfc::ranged`; the
original's light activation sets the attenuation 0.8/R and the radius as
the far plane only then). None of the 1439 lights in the installed levels
and object library has the flag without a radius (corpus check,
`shipped_start_room_lights`).

## Voxel light node (`3D0C`)

Status: **verified** (REA on the node reader and the GI injection; every
`.rfc` of every pack parses). A voxel light (class `0x41`) is a glow the
original adds straight into its voxel GI volume around the node, never onto
surfaces (see `RENDERING.md`, Voxel GI). Body after the node header, 32
bytes:

```
u32  ?            0 in every node
f32  rgb[3]       sRGB colour
f32  ?            1 in every node, unread
f32  intensity    counts by its square root
f32  radius       cm; the GI injection never reads it
u32  ?            0 in every node
```

The corpus holds 23: four each in `exanima05` and `exanima07`, two in
`exanimac1`, and one in each glowing object's model: `embers a01`
(Objlib), and in Objects the two salves (`jarsalve a01`, `a02`), the power
crystals, `pedestal hand`, `repairsphere a01`, `resdeviceubb a1` and
`teleporterubb a1`. A glowing item pairs it with an unlit additive glow
mesh: the menu's Healing Salve (`JarSalve A01`, placed on the left shelf)
has `@Omni001`, (0.216, 0.678, 1.0) at intensity 16, 3 cm above the jar.
The salves', power crystals' and repair sphere's nodes carry node flag
`0x10`, the others 0 ([?] meaning). `chunk::tag::VOXEL_LIGHT` was called a
mesh tag before.

## Level (`3DED`)

Status: **verified** (REA on the loader; `exa-tool corpus levels` decodes all
29 levels).

Tile-grid dungeons are assembled from modular sets in `Resource.rpk`:
`gews_*` wall sets (`TGEWallSet`) and `gefs_*` floor sets (`TGEFloorSet`).

```
u32  n_wall_sets;  char name[16] × n     "GEWS_UWA01"
u32  n_floor_sets; char name[16] × n     "GEFS_WodPlA1"
u32  width, height                       32×32, 32×40, 64×64, 24×24
u32  legacy_marker                       600 → planes B and C use an older bit layout (converted on load)
u32  ?                                   600 in retail files
u32  plane_a[width × height]             edges and corners
u32  plane_b[width × height]
u32  plane_c[width × height]
```

Plane A packs four 4-bit edge codes in the low 16 bits (top, left, bottom,
right) and four corner codes in the high 16 bits. The engine fills borders
with fixed values (`0x20010007` top row, `0x00120070` left column,
`0x12007000` right column, `0x01200700` bottom row, distinct corner values)
on every load, overwriting whatever the file stored; Exarust's grid reader
does the same (`level::fill_borders`). The corner values are
`0x20130077` (top left), `0x32017007` (top right), `0x01320770`
(bottom left) and `0x13207700` (bottom right), written after the whole top
row, both columns and the whole bottom row. `7` is a solid
wall edge. Planes B and C (floor and ceiling data) and the selection of set
pieces are decoded in the grid-builder work.

Set pieces are named `<prefix><type><sub><variant>`: prefix `+` main piece,
`[` attachment; type `W` wall, `C` corner, `F` floor, `R` roof/ceiling,
`T` trim; sub-types such as `CA` centre, `LF`/`RF` left/right, `DF` door
frame, `IA`/`OA` inner/outer corner; a two-digit variant.

## Grid building

Status: **verified** (REA on the builder; `arena` and `exanima01` rebuilt in
Exarust match the original look).

- Cells are 6 m (600 units). Cell `(x, y)` is centred at
  `((x − w/2) + 0.5) × 600, 0, ((y − h/2) + 0.5) × 600`; border cells are
  never built; a cell is built only when plane A has the open flag `0x80000`.
- Plane C: bits 0–3 wall-set index (`F` = no cell), bits 4–7 floor-set index
  (out of range = no floor), bits 8–15 centre-floor variant, bits 16–20
  special tile type, 21–22 its rotation, 23–27 which matching trim to use.
- Plane A: side `i` (0 back/−Z, 1 left/−X, 2 front, 3 right) has edge code
  `(A >> 4i) & 0xF` and corner code `(A >> (16 + 4i)) & 7`; bit 3 of the
  corner nibbles are flags (`0x80000` open cell, `0x800000` terrain cell:
  its floor is terrain, see the cap below and
  [TERRAIN.md](TERRAIN.md), Blocks in grid levels).
- Plane B: the matching 4-bit variant of every edge and corner.
- Pieces are authored for side 0 and rotated by `i × 90°` about +Y (rows
  `[cos, 0, −sin]`, `[0, 1, 0]`, `[sin, 0, cos]`), positioned at the cell
  centre; their stored transform is ignored.
- Wall sets index pieces `+W?nn` (`C` straight, `D` door, `L`/`R` ends),
  `+C?nn` (`L`, `R`, `I`, `O` for corner codes 1–4), `+R?` ceilings (`M`, `L`,
  `R`, `B`, `C` → slots 0–4) and `+T??nn` special tiles; a fourth character
  `B` marks an alternate piece used on sides 2 and 3. Only top-level nodes
  are pieces: `+R…` and `+F…` nodes under a piece are its own strips
  [inferred from the data: all 35 `gews_*` sets hold every piece and slot
  piece at the top level; the only piece-named nodes below are the pieces'
  own `+R…` strips, one `+RBA02` under an occluder in `gews_ubb01`, and a
  `+WCA00` inside a special tile in `gews_usa01` and `gews_uwb06pb`, which
  must not replace the set's straight wall]. Floor sets index `+FM`
  centre variants and `L`, `R`, `B`, `C` edge slots 1–4.
- Per cell: centre floor variant and ceiling slot 0; per side, edge code 0 →
  floor and ceiling slot 3; 7 → straight wall; `B` → door; 1 → left end plus
  slot-2 strips; 2 → right end plus slot-1 strips; 3 → both ends; every wall
  adds slot-3 strips. Per corner, code 0 → floor and ceiling slot 4; codes
  1–4 → corner piece, floor slot 4, ceiling slot 3.
- Special tiles: a mask per type removes the regular pieces they cover:
  `7777FFFF`, `7070FFFF`, `7077FFFF`, `7777FFFF`, `7777FFFF`, `7007000F`
  (types 6–9), `00770FFF`; types 6–9 keep the centre floor. The table holds
  the masks for side 0; at start-up the game turns each into rotations 1–3
  (each edge nibble and corner triple moves one side; the `0x8888` flag
  bits stay), and a cell reads the one for its rotation. The cell places
  the nth piece of its type (bits 23–27); past the last it places the last,
  and with no piece of the type at all the wall set's first special piece.
- A floor set named exactly `Terrain` (a whole-name comparison) is never
  loaded and brings no pieces: the terrain is the ground there.
- The builder keeps one catalog of wall sets and one of floor sets for the
  session. A level's grid lists the set names its cells index; each name is
  looked up in its catalog and registered on first use (the whole name
  compared, as the engine's 16-byte name is), so two cells or two levels
  naming the same set share one loaded set. Registering a wall set only
  records it; registering a new floor set also loads it at once (the load
  sets the loaded bit before reading the set's pieces). Before the cells
  are built a pass loads every set still unloaded, wall sets then floor
  sets; there a floor set named `Terrain` is marked with flags `0x7E01`
  (the loaded bit with six more) instead of loaded. A floor set
  registered by the grid reader is therefore already loaded when that pass
  runs, so the `Terrain` marking applies only to an entry whose loaded bit
  is clear [open: Exarust never loads or places a `Terrain` floor set, as
  above; whether the original's first registration of one loads its
  `GEFS_UWA01` fallback has not been compared in a running game]. The
  editor's set getters return a catalog entry by its index.
- A node or character is sorted into the room of the cell it stands in,
  `floor(x / 600) + w/2` (the conversion's rounding mode is set towards
  −∞), clamped to the grid for nodes.
- Floors are merged into a `+Floor` mesh per cell (Exarust too); walls
  stay separate objects. Each floor entry (centre variant, edge strip or a
  piece's `+F…` strip) is placed by its side's rotation alone, at the cell
  centre: the entry node's stored transform is not used. The merged mesh
  is regrouped by material, given the planar UVs below, welded and
  converted to render form with the vertex-cache reorder (its render flags
  gain `0x30000`), so its triangle 0, which the Ground Query ignores, is
  the reorder's first. The centre variant's children are cloned into the
  cell as nodes of their own, at the cell centre with their stored
  rotation; an edge strip's children are not used. A set piece's own
  floor nodes keep the file's triangle order: the model import converts a
  mesh with the reorder only when it has modifiers and its `flags2` has
  `0x100000`, which no shipped mesh node has (0 of 24 365). After the cells the builder resets the room
  states (every room hidden; the debug view of every room shows them). The ceiling strips also make a per-cell
  `+Ceiling` mesh that is never drawn (its node is marked externally drawn;
  its purpose is not known); what shows of the ceilings is the room's lid
  below.
- Every `+`-material triangle of a cell's floor (the centre variant, the edge
  strips and the pieces' `+F…` strips) gets planar UVs `u = x/600 + 0.5`,
  `v = 0.5 − z/600` in cell-local cm, after the piece's side rotation: one
  square repeat per cell. The stored UVs are discarded. Ceilings, walls and
  non-`+` materials keep their stored UVs.
- Direct children of wall, corner and special-tile pieces are redirected:
  `+F…` is the piece's own floor strip and replaces the floor set's strip on
  that edge (slot 3, or 4 for corners). Its `+` materials take the floor
  set's own `+` material. `+R…` is its ceiling strip and replaces the
  ceiling slot.
- Shells: for a cell in a room, every placed piece's direct `[…` children
  (the occluders: `_black` boxes from the floor to 2.7 m behind the
  facade, more for corners and special tiles; most reach the cell edge,
  but the plain walls and inner corners of `gews_tsa01`, `gews_uwa01` and
  `gews_UwA01p` stop 2.6 m from the cell centre, 40 cm short of it, where
  those sets' floor strips do not reach either) go to the room's occluder
  strips, and its `+R…` children plus the ceiling slot pieces the cell
  selects (flat `_black` at 4 m; a wall's own strip ramps from 4 m 1.5 m
  inside the cell down to 2.64 m at its edge) to the room's ceiling
  strips, in world space. After the grid each room
  has one position-only occluder shell and one ceiling shell (its lid),
  drawn by the room manager ([RENDERING.md](../RENDERING.md), Rooms and
  black fill), never as scene nodes. Some other sets give occluders
  textured materials (`gews_ubb01`) or nest them deeper (`gews_uwb06b`)
  [not checked against the original's builder].
- Ceiling cap: an open cell without a wall set (nibble `F`) whose plane A
  has `0x800000` adds ceiling strips from the first wall set to its room
  (the middle slot; per side, edge 0 → slot 3, walls → the wall piece's own
  `+R…` or slot 3; per corner, 0 → slot 4, 1–4 → the corner piece's own
  `+R…` or slot 3) and builds no wall, floor or occluder. `exanima01` has
  104 such cells; the flag's other 578 cells there have a wall set and
  terrain for floor. Levels without wall sets build nothing from the grid.
- Rooms (the original's flood fill, reproduced exactly for the live
  arena hub: 10 rooms, 18 links, the same room per cell): the seed is the
  first open cell (inside the border) of the last row that has one. Cells
  behind doors wait on a stack of door seeds, last in first out, each
  starting a new room unless a room reached it meanwhile. A room spreads
  over every edge but walls (7) and doors (`B`); a closed cell reached that
  way joins the room without spreading. A door edge records a link (the
  cell, the cell behind it) when the cell behind is open and does not face
  the door with a wall; links into the room itself are dropped after its
  flood. Open cells no door path reaches get no room. `exanima01`: 153
  rooms, 356 links, every open cell in a room.
- Portals: each door link is a portal sized from plane B's side nibble
  (0: 82 × 245 cm, otherwise 115 × 290 cm, special tiles 200 × 340 cm).
- Every level with a grid chunk, the outdoor arenas' (no wall sets)
  included, puts the scene in grid mode, which limits its terrain to the
  terrain cells ([TERRAIN.md](TERRAIN.md)).
- The marker and skip words are 0 and 600 in every level; the builder reads
  only width, height and the planes.

## Environment (`EC00DC00`)

A fixed 248-byte record in every level file (29/29 decode;
`exa_formats::environment`). Only some fields are read by the 0.9.5 runtime:

| off | type | meaning |
|---|---|---|
| 0x00 | u32 | flags: `0x10000` always; `0x20` on the outdoor terrain arenas, where the voxel GI's light steps draw the volume's top slice instead of clearing it (the injection's instance count is `D − floor` rather than `D − 1 − floor`); a record already loaded with `0x100` is replaced by a fresh one rather than read over |
| 0x04 | u32 | sun mode: 0 auto, 1 off, 2 on (stored; the presets below decide) |
| 0x08 | f32 | sun altitude: 0 down, 0.5 horizon, 1 zenith (default 0.7516) |
| 0x0C | f32 | sun azimuth: 0 towards +Z, growing towards −X, ±1 towards −Z (default −0.21) |
| 0x10 | f32 ×4 | sun colour, sRGB (0.75 grey) |
| 0x30 | f32 ×4 | secondary ambient, sRGB (0.04 grey on most levels) |
| 0x40 | f32 ×3 | **main ambient colour**, sRGB (0.6275 grey, warm on some arenas): the shader's `Ambient` |
| 0x90 | i32 | top of the level's height grid, cm; the loader fills it from 0x98 when it is 0 (arenas 1, 2, 4, 5, 6). The navigation grid's columns reach 25.5 m down from it ([NAVIGATION.md](../NAVIGATION.md)); Exarust also takes it as the highest point when 0x98 is 0 |
| 0x94 | i32 | lowest point of the level, cm |
| 0x98 | i32 | highest point of the level, cm (fog anchor, top of the GI volume) |
| 0xD0 | f32 | added to the reverb decay (1.49 s) |

Other fields (fog colour 0.5, a cubemap name `EnvMapIA01`, …) are stored but
not read. Without the record a level gets ambient 0.314 and extent 0..3.4 m.

Sun direction (Y up, unit vector towards the sun): θ = (1 − altitude)·π,
φ = −azimuth·π, `(sin θ sin φ, cos θ, sin θ cos φ)`. Light travels the
opposite way. The sun's intensity is 3.0, or 4.5 with the sky.

The game overrides the record per level: story levels and `arena1`–`7` use an
indoor preset (no sun, sky or fog, black background). The outdoor arenas
`arenao1`–`5` get sunlight, a sky, fog (about 1 km) and randomised weather.
Elsewhere, "auto" lights a sun only when the level has no lights at all.
Exarust applies the presets and the ambient colour (`exa_world::environment`),
with the rules themselves in `exa_world::scene_env`: the sun/moon path and
daylight factor, the day record's pick-and-blend, cloud dimming, the linear
fog's near and far distances, the clear colour and the rain/lightning state.
A tile-grid level built the original's older way is forced to a black
background and 0.5 grey fog, and, unless it has terrain, an ambient of 0.6275
and a global light of 0.75. The day record track is a constant table in the
executable (not decoded yet) and the weather's sound and lightning effects
are not reproduced: Exarust keeps the outdoor haze as the fog stand-in,
uses Bevy's physically based atmosphere lit by the level's sun for the sky
(the original's sky shader is not decoded). At a level load the outdoor
preset draws the time of day, the rain, the fog distance and the clouds from
a clock seed (the arena's match start seeds it with the tick count and lets
only `arenao1`–`4` draw a night); Exarust shows the drawn sun direction and
fog but not the rain, the cloud dimming or a dark night, which need the day
record track. The story levels pick a 1.4, 1.8 or 2.0 fog variant of the
indoor preset per level; with the indoor fog off the variant does not change
the picture, so Exarust applies the 2.0 base to every indoor level.

## Starts, characters and placed objects

**Player starts** (`exa_world::start`). Facing convention: yaw gives a local
+Z of (sin yaw, 0, cos yaw), and characters face their matrix's Z row.

- New game in `exanima01`: hard-coded at about (81, 0, 39.2) m. The
  "unknown" background wakes lying, facing yaw 150°; the other backgrounds
  start at (82, 2.1–3.0, 39.2) with yaw −50°.
- Arena hub: (0, 0, 3) facing −Z. Old `arena`/`arenae`: (0, 0, 5) facing −Z.
- Arena matches: a centre per arena (`arena1` (0,0,3), `arena3` (−3,0,3),
  `arena4` (−15,0,−4.5), `arenao3` (9,0,1), `arenao5` (8,0,1), …; see the
  code). Fighters stand on a ring of radius min(0.5·teams·size + 1, 3.5) m,
  each facing the centre. Per team t of k: spread = 2(k−1)/(k+1),
  a = 6t/N − spread/2 + m·spread/(k−1), θ = 2π(3 − a)/6,
  position = centre − r·(sin θ, 0, cos θ). In a duel the player stands 2 m
  along +Z.
- Level transitions: the arrival marker in the new level's placed objects.
  It is an object with a volume section (`0x8000AC07`, an invisible 50 cm
  box) whose flags' low byte is `0x40`, with the entrance number at body
  `0x0c` and the previous level's id (from `locales.rdb`, which is the level
  list) at body `0x10`; the object's own name is the level it connects to.
  The 54 shipped markers are all in their level's own item database
  (`exa_formats::objdb::Volume`) and `exa_world::player_markers` reads them
  with their world positions. The marker names the player only when the
  level's two session variables hold those same words: the entrance
  variable (the arrival word a journey or a start sets) and the previous
  level id. The player gets its matrix;
  followers stand at offsets (−1,0,−1), (1,0,−1), (0,0,1.5), (1,0,2) m in its
  frame.

**Characters (`CAC00001`)**: `i32 n`, an optional local character database
(`CECDDB00`, an RDB with magic `0xDBACCD00`), then n × `CAC0CA00`. Each is
`u32 id` (low 28 bits = record; `0x40000000` = world database), `f32 pos[3]`
(cm), `f32 yaw`, `i32 condition` (`0xA00` = dead, placed from its pose), then
sub-chunks: `CAC0EB00` pose as a bone tree (per node 56 bytes: a 3×4 matrix
in world space, a u32 word that holds the bone number, and an i32 child
count; depth first), `CAC0E100` legacy flat bone matrices (48 bytes each,
one world matrix per part slot 1–18, then two unused zero slots), `CAC0EA00`
motion state, `CACE0F77` AI home (saves). A world-database character is created
only in its own locale: the record's own id bit `0x40000000` set and its
stored locale different from the level's `locales.rdb` id leaves it out
(REA on the character section reader); a level's local records are always
created. Exarust filters them when the level's locale resolves, keeps the
pose records (frame, word, child count) and maps the bone tree by the
nearest child rest offset within 20 cm (a record with no child is skipped
with its subtree); the flat slots go by the saved part table, since the
shipped files' order is pelvis, belly, chest, right arm, head, left arm,
legs. Corpse placements carry y = 0 and yaw = 0 and their saved parts lie
on furniture 3–260 cm up; the original ignores the placement's position and
yaw and takes the character frame's translation from the restored root, so
Exarust does too. `exanima01` places 39 characters, 7 of
them corpses. Hostility comes from each record's roles in `charroles.rdb`.

Character records (`0x00CDACvv`, the low byte the version; framed as tag +
size, the record ends at its size): name[16], surname[16], physique f32×2,
height (−1…1, positive is shorter), age (0…1), skin colour u16×2, hair
style, hair colour u8×4, face styles u16×2 (read by every version),
voice[16] (`??0N` gives voice number N − 1, clamped at 0, and any other
third character voice 0; the shipped names are `vi01`… `vi08`), pitch,
profession (bit 0 female, byte 1 race, `0x0100_0000` while the second
weapon set is out; one record sets `0x40`, another `0x10000`, and the
reader keeps those bits), last locale, four held items {id, flags} (the
out set's main and off hand, then the stowed set's; flags `0x0100_0000`
the character's half-sword hold (the last weapon's flag wins) and
`0x0200_0000` the item's flipped side (the character build sets the held
item's flip byte and builds its weapon record from the side six bytes
on), both read for weapon-section items only; none of the 477 level
records sets a hand flags word or the second-set bit), then the worn items: `i32 n` and
n × {id, flags}. The flags beside the items are part of the record and
are kept; in the inventory, bit `0x100` marks a copy that goes with the
hands. Ids with `0x80000000` refer to the
level's own object database (`DBC0` → `DBDB`, an RDB of item records like
`objdb.rdb`'s). Across the 29 levels, all 477 placed characters have a
record and 908 of their 979 worn items resolve locally (`exa-tool corpus
levels`). Exarust spawns every race in its own body with its own moveset
(see `races.rdb` in OTHER.md). Only the human frame is physical and
dressed, and dead bodies of other frames are not shown yet.

The rest of the record, in order (versions 5–7 alike up to the inventory):

| field | type | meaning |
|---|---|---|
| feral level | f32 | 0…1: how far gone an undead is (weaker, looser, undead voices); 0 for the living and every non-human race |
| pools | u16 ×3 | yellow (current health) and red (the ceiling it heals to) as shares of the maximum, and focus; share = value / 65535 |
| seed | u16 | random at save |
| combat skill | f32 | 0…100, the AI's skill |
| undead voice | u32 | which undead voice set a feral character uses |
| traits | u8 ×4 | value + 100 (−100…100); the AI reads the second and third |
| search seed | u32 | read by the AI's search activity |
| experience | i32 | multiples of 5000 in the levels |
| class word | u32 | 0 in the shipped data; the story's unknown background writes `0x510000`, the domain awakenings their bits under `0xFF00FFFF`; Corlian's narration asks for `0x400000` under `0xC00000` (REA: the record reader keeps it beside the experience; the story event handler reads and writes it) |
| skills | `i32 n`, n × {u16 slot, u16 points, u8 k, k bytes} | six slots: Close Combat, Ranged Combat, Armour, Shields, Insight, Concentration; byte i = the technique chosen at level i (1-based id, at most six); one level per 5000 points |
| inventory | `i32 n`, n × {u32 item, u32 flags, s16 x, s16 y} | carried items; the saved cell in sixteenths of a GUI unit, x low and y high (`0x00040028` is the default (40, 4)) |
| roles | v7: `u32 count`, `u32 len`, len bytes | count × {u32 role, f32 weight, u8 flags (bit 0 explicit), u8 inherited count, u8 n, u8 pad, n × u32 variables}, newest first |
| relations | v7: table, then `i32 m` × {8 bytes, table} | table = `i32 n`; if n ≥ 1: n × {character, offset}, `i32 len`, blob; none in the shipped data |
| saved state | `i32 n`, n × {u32 tag, u32 value} | `CECC0001` heal pool (f32 red still to heal), `CECC0002` potion expiry (world clock, s) |
| sub-chunks | {u32 tag, i32 size, payload} to the record's end | `CDEC01`/`CDEC02` powers: f32 potential (4.0 for a new thaumaturge; the story's memory fragments and awakenings change it), ten u32 slots, `i32 n`, n × {u32 id, u32 flags; with flag `0x10000000` an `i32 size` and size − 4 bytes}; `CDEC12` origin: u32 level id, u32 local id (tag included) of a character the door flush moved from the local database to the world one; `CDEC00` loadouts: `i32 n`, n × {u32 word, four {id, flags}, `i32 count`, count × {id, flags}}; `CDEC00` and `CDEC12` never occur in the shipped data |

Versions 5 and 6 (the legacy reader) differ after the inventory: roles are
`i32 n`, n × {u32 role, u32 ignored}, each added in turn (with its parents
from `charroles.rdb`; a role already held is not added twice, and one held
only as a parent becomes explicit), except that a first role of 13
(Disposition), 27 (XA_Proctor) or 22 (Skeleton - Wait) is replaced by 8
(Corpse), 26 (XA Undead Bandit) or 9 (Skeleton), each followed by 33
(Activity Wait). The reader compares the first entry's id before it skips
the list, so with `n` = 0 it compares the word after the count (the first
relation word);
relations are skipped (version 5: `i32 n` × 16 bytes, `i32 m` × {8, `i32 k`
× 16}; version 6: a table, then `i32 m` × {8, table}, all skipped);
powers are 16-byte entries. Every placed character's record is version 7;
24 unplaced records in the levels are versions 5 and 6, as are 14 of the 21
arena actors in `actors.rpk` (each actor file is one record followed by its
own item database).

**Techniques and perks.** The original turns the learnt techniques into the
perks its combat and body read: Close Combat 1–4 Remise, Feint, Fend,
Riposte; Armour 5 Security; Shields 1–6 Counter, Synchrony, Ward, Persist,
Endure, Mobility; Insight 6 Iteration; Concentration 1, 5, 6, 8 Sustain,
Abstraction, Clarity, Volition. A body packs them into its technique word,
rebuilt from the record (each skill's techniques read one per 5000
points): Close Combat's four at bits 0x1 to 0x8, Security 0x1000, Shields'
six at 0x100_0000 to 0x2000_0000, Iteration 0x80_0000, Sustain 0x10_0000,
Abstraction 0x40_0000, Clarity 0x20_0000 and Volition 0x1_0000; the
powers read those last five. Close Combat 5–8 (Draw, Impel, Brace, Dual
Wield) give none (the first three are marked unavailable; 37 level records
learn Dual Wield). Armour 1–3 are the Manoeuvring in Armour tiers: the
armour builder takes the highest learnt and lowers encumbrance by 0.3 per
tier; Armour 4 is Deflection (worn coverage up: OTHER.md, Armour and
Encumbrance). The name table has a
seventh skill, Meditation, without a slot or techniques.

**Saving.** The save works in single precision: yellow and red as
value / max × 65535 in single precision (red 0 unless it is positive, NaN
included), focus ×
65535, each converted by the SSE instruction (nearest, ties to even; NaN,
infinities and values past the 64-bit range give the indefinite integer)
and cut to 16 bits; the seed as 0xFFFF (a random one when a body is
released); the saved-state list anew (a heal pool when positive, then the
potion when the body has one); and the body's condition word into a field
of the live record that is not in the file (established from the store's
source field, the body's condition word, in the REA listing). The load works in double precision: red, then yellow, as
f32(max × (stored × u)) with u the double nearest 1/65535
(`0x3EF0001000100010`), focus as f32(stored × u); the spawn computes the
pools the same way. Its saved-state loop reads the last entry's value for
every known tag (harmless with one entry; with both, the heal pool gets the
potion's expiry), and what no entry names keeps its value on the body.
The store's only caller is the story save writer, which runs it for every
scene character before it writes; the load is the last write of the player
spawn and of the spawn from a placement (whose reader first fills the
yellow and red pools of a living record that saved no red). Exarust: the
story saves store the player's health (`exa_game::save_live`, the other
characters are not saved) and the player spawn loads it.

**Writing.** The game's writer stores version 7 only: the fields in the
order above, then the roles as `u32 count`, `u32 length` and the entries
(each keeps its stored weight), the relation tables, the saved state, and
the sub-chunks it has (powers always under `CDEC01`, the reserved words,
then the loadouts). Three details of its behaviour:
- the voice field is rebuilt from the record's voice number as `vi` and the
  number plus one (a 32-bit signed sum) by the game's formatter: decimal,
  padded to two digits, 0 as `00` and a negative sum as `0` (`vi01` is
  number 0; from number 9 on the third character is not `0`, so the reader
  takes voice 0 back); the stored name is not copied. Two shipped records
  (the villager and Derrin of `xac_derrin`) store `HM04` (number 3), which
  a save rewrites as `vi04`.
- the four traits are written as the SSE conversion of the value (nearest,
  ties to even; NaN and values out of range give the indefinite integer,
  low byte 0) + 100 in a byte, wrapping.
- the names are the 16 stored bytes; Exarust reads one character per byte
  and writes each back as its byte.
- the powers are written only when they have an entry, the origin pair
  only when its first word is not 0, and the loadouts only when there is
  one; a power gets the blob flag exactly when it has a blob (one of size
  4, no bytes, keeps it).
- a skill is written only when it has a chosen technique: its points, the
  technique count up to the first empty slot (at most five, so a sixth
  technique is dropped) and that many technique bytes. A skill with points
  but no technique yet is lost.
- an inventory entry's third word is the saved pack cell: two signed
  16-bit words, x low and y high, in sixteenths of a GUI unit. A new entry
  gets (40, 4), `0x00040028`, which is where a given-back item lands. The
  item panel's character-list load reads the same 12 bytes.

`CharacterRecord::to_bytes` writes exactly those bytes: all 485 version 7
records of the shipped levels and actors (478 + 7) come back byte for byte,
the two non-canonical voice names aside
(`exa_formats::characters` test `shipped_records_write_back_byte_for_byte`).
The profession word keeps its bits other than the female bit and the race
byte as read (one shipped record sets `0x40`).

**Defaults.** A new record (`CharacterRecord::new`) is blank, with yellow
and red at 0xFFFF, focus 0 and voice pitch 1. The creator's reset
(`apply_creator_defaults`, on a new record `reset`) sets a male human (the
whole profession word 0), physique 0.5/0.5, skin colour 0x8000/0x8000, hair
style 0, hair colour bytes `40 80 40 00`, voice number 0, pitch 1, yellow
and red 0xFFFF, and appends the underwear (item 8, flags 0) to the worn
items; it leaves every other field, focus included, as it was. A copy of a
record (`duplicate`) is written and read back and loses its id. The
creator's presets come from its database by name and have their name
cleared (`CharacterData::from_preset`).

**The live record** (`exa_character::record`, `CharacterData`). The record
in memory carries a reference count (the constructor starts at 1; releasing
the last holder unregisters it from the world database when its id has
`0x40000000` and from the level's own when `0x80000000`, the same bits an
item id uses), and a
second, unsaved item list the game keeps beside the inventory. The rules:
- the underwear rule appends item 8 to a human (race byte 0) whose worn
  items do not set bit `0x02` of the pelvis's layer-0 occupancy byte; the
  game does not check that item 8 exists.
- the equip conflict pass first refuses the equip, changing nothing, when
  a worn item whose occupancy table ANDs non-zero with the new item's on
  any of the 20 bones has an equip lock over 50 (the byte `0x24` from the
  start of its model section, OTHER.md, Object database items: the golem
  suit and the ogre armour and greaves, 100). Otherwise it takes off every
  overlapping worn item, in order; a worn item whose record cannot be read
  is left on.
- the hands are four slots: two hands, then a second pair (another saved
  set of hands). An item held more often than the character owns it has its
  extra hand and loadout references cleared, the second hand of a pair
  first; only the id is cleared and the flags stay. Putting the hands away
  (`stow_hands`) appends their items to the inventory, marked with `0x100`
  for the first pair and listed twice when both hands hold one item.
- removing an item (a trade) takes the last inventory copy that is not
  marked equipped, else the last copy; with none in the inventory the worn
  list loses its copies through the game's forward loop, which moves on
  after a removal (a copy right after a removed one survives) and runs to
  the list's first length (a copy at the old end can take the last kept
  item with it); then it clears the surplus references. In a loadout an
  item comes out of the worn list, else one surplus hand reference goes in
  each pair. Removing it everywhere also empties the staged list and every
  saved loadout.
- the skills are six slots of 5000 points per level. The record's own
  technique check (asked by the arena and the powers tree) looks at the
  five written slots only: the first holding the technique counts when the
  points fund its level. Unlearning a level removes its technique (the
  later ones move down) and, in the same skill, every technique that needs
  a removed one, by the game's table: Dual Wield needs Remise or Riposte,
  each Manoeuvring in Armour tier the one before, Synchrony Counter and
  Ward Synchrony, Continuity II Continuity and III II (an empty slot reads
  the previous skill's eighth entry, so in Ranged Combat an empty slot
  counts as needing ids 1 or 4). The cascade scans the first four slots, resumes at the second
  after a removal and stops at the first empty slot it keeps; the points
  lose 5000 per technique removed, in 16 bits. A level past the chosen ones
  clears its slot and sets the points to (chosen − 1) × 5000, also in 16
  bits.
- health is saved and loaded as described under Saving.

Evidence: REA on the record's item-list, hand, loadout, skill and save
routines, with the assembly for the save's and the load's arithmetic, the
trade's copy choice and worn loop and the unlearning cascade, and the
prerequisite table read from the executable's data; the shipped apparel
makes the conflict pass take the braies off for trousers and keep a shirt,
and refuse anything over a worn golem suit (`exa_character::record`
tests).

Evidence: REA on both record readers, the writer, the constructor and the
creator's reset, the inventory and relation readers and writers, the
technique routine, the armour builder, the save hook and load, and the
skill and technique name tables; every record of the 13 level databases
(478 version 7, 20 version 6, 4 version 5; 26 deleted entries and two
stubs that are not records) and of `actors.rpk` parses to its end
(`exa_formats::characters` corpus tests, `exa-tool characters`). Every
living placement stores full pools, and every living human is feral (0.4,
0.42, 0.5 ×27, 0.84 ×21, 1.0 ×47).

**Stats derived at spawn** (`exa_formats::character_stats`). The spawn
runs the character builder, then registers the body (its last call is the
character's init), then the armour pass (which sums the encumbrance:
OTHER.md, Encumbrance), the reach pass and the load of the pools. From the record (h its height, kept within −1…1; f its feral
level, kept within 0…1) and its race (or the built-in record):

| stat | rule |
|---|---|
| body scale | min(race scale, 1.5) × (1 − 0.05·h): a dynamics factor (limbs' muscles 1.25 × it, √scale in turns and reach), not a mesh scale |
| size | race size × (1 − 0.05·h): held weapons' reach and the unarmed hands' stiffness (OTHER.md, Weapon record) |
| standing pelvis | 109.5 − 11.25·h cm over the floor (the spawn places the body at it less 8 cm) |
| leg reach | 107.2 − 11.1·h cm (the init's, written after the builder's 108.5 − 11.25·h) |
| locomotion clock | × 1/(1 − 0.1·h) |
| most energy | 1, or 1 − 0.1·f |
| step reach | 80 cm·√scale·(1 − 0.3·f)·(1 − 0.2·encumbrance), with the armour pass's encumbrance (the reach pass runs after it) |
| support pins' factor | race `0x60`, less 0.25·f² when feral (every earlier race-byte value is overwritten) |
| head | pose gain × (1 − f), muscle factor × (1 − 0.8·f) |
| walking arms | 0.2 − 0.15·f, at least 0.05 (the arms in the walk and run cycles) |
| sprint gait | the race's sprint row moved toward its jog by f (OTHER.md, Races) |
| perception | race `0x110`, or 1 − f/2 when feral |
| voice | pitch: the record's within 0.9…1.07 (race byte 7, the hulking ghoul, 0.85); volume: scale × race `0x1B4`; attack-voice step: race `0x1C4` − 1, or 1 when feral |
| clip-rate base | race `0x5C` |
| balance bonus | the race record's, by race byte: 5 (Fael), 6 and 7 (the ghouls) 2.0, 8 (gobbler) 1.5 |
| arm relaxation | the race record's, by race byte: 5 (Fael) 0, 7 (hulking ghoul) 0.5; golems 0.5, byte 17 (the boss) 0 |
| footstep volume | the body scale, doubled over 1.3 (a double compare); race byte 3 (ogre) 5. It multiplies the footsteps' and landing steps' gain |
| golem | bit `0x10` of the race byte (not the skeleton or the wraith): walks on `Golem_Stp` whatever its race names, its golem suit starts powered |

The init's race-byte branches write more (the pin and clip-rate factors,
the stance and damping, the voice volume and attack-voice step, the
perception), but the same init overwrites them from the race record
afterwards; only the rows above and the health and rule bits survive.

Maximum health is 0.25 × the race's health factor, then by race byte (the
record's, which also picks the race): 3 (ogre) 1.5 and 4 (Sir) 1.0 unless
a golem; golems (bit `0x10` of the byte) 0.5, byte 17 (the boss) 1.0; then
2 (ancient), 6 (ghoul) and 9 (manipulator) 0.375, 5 (Fael) 0.75, 7 and 8
(hulking ghoul, gobbler) 0.5. Only the manipulator differs from 0.25 × its
race's factor (0.375, where its factor 1 gives 0.25). Yellow and red start
at the maximum and the load sets them to the saved shares, in double
precision (max × (stored × 1/65535), see Saving).
The placement reader first sets both pools full when a living placement's
record stores red 0: the arena's opponents and proctor store 0/0 and spawn
full.

The init's rule bits (the body's rule word):

| bit | set for | read by |
|---|---|---|
| `0x1` | creatures (race bytes 3–9), race second word bit 0 | the held-item pass (no fist sphere), the AI |
| `0x2` | living humans not feral, creatures | bandages and potions |
| `0x4` | over half feral, creatures, second word bit 1 | the AI only |
| `0x8` | feral humans, skeletons, ancients | damage: blows take no red health, their red share comes off yellow (OTHER.md, Applying damage) |
| `0x10` | living humans not feral and first word bit 3, in the story | the AI manager's revival |
| `0x20` | ogre and Sir, first word bit 7, second word bit 2 | red regeneration, when `0x100` is clear (OTHER.md, Regeneration) |
| `0x40` | ogre and Sir, first word bit 5 | damage: a quarter of the daze, no swing stall |
| `0x100` | golems (first word `0x3000`, by the armour pass) unless they wear their kind's core (item 500 for `0x2000`, 431 for `0x1000`; every placed golem does) | blocks red regeneration |

Feral levels clear `0x2` and `0x10` and set `0x8`. In the story levels the
97 living humans spawn with most energy 0.9 (×47), 0.9158 (×21), 0.95
(×27), 0.9576 and 0.9602, support pins 1.0 to 1.21, no head gain for the
47 at f = 1, and rule bits `0xC` (×68) or `0x8`; every one of the 451 living
characters spawns at full health. Exarust's body reads the most energy, the
head's gain and factor, the walking arms and the scale (RSQ.md, Physical
body); its held weapons and fists are held by its size, scale and
encumbrance (OTHER.md, Weapon record); the player and the duellist spawn
from a new human record.

Evidence: REA and `exe.asm` on the builder, the init, its head setup, the
body tick's walking arms and energy cap, the spawn's call order, the
placement readers and the readers of the rule bits; corpus tests over
every placed character and arena actor (`exa_formats::character_stats`,
`exa-tool characters`).

**Placed objects (`DBC0` → `DBCE`)**: `i32 n`, then n × `DB01`. Each is
`u32 node id` (`0x80000000` = local objdb `DBDB`, `0x40000000` = world
objdb), `u32` placement flags (version `0x3D23`), `u32` object flags, a 3×4
matrix (cm), container slot, a field, and the same node overrides a prop
carries (`3DE0ECAC` transforms, `3DE0ECDB` mesh positions; above). `exanima01` has 1888, all in the world (slot 0). Exarust
spawns each as a static model, its item's model from `Objects.rpk` or
`Objlib.rpk` (1763 in `exanima01`, none missing). Scripted (`@`) objects and
model-less triggers or markers are skipped.

The object flags word is copied onto the object's root node under the mask
`0xB80000`, as a prop's is, and the placement flags' bit 4 (`0x10`) also sets
node flag `0x80000` on that root (`PlacedObject::is_static`). Unlike the prop
reader, the placed-object reader does not spread `0x80000` to the nodes under
the root, and what the root's flag does to the model's bodies is not traced,
so Exarust registers a placed object's bodies whatever these bits say (or
keeps them for their mechanism). 240 shipped placed objects carry the bits,
both on every one of them: `exanima01`'s tongs and two back packs,
`arenao1`'s bundles, clothes pegs and tableware.

Bits 16–23 of the placement flags word are the object's condition byte c.
For items whose model section sets bit 0 (`OTHER.md`, object database), the
voxel lights directly under the model's root shine at k = (1 − c/255)² of
their intensity, and the meshes directly under it have their emissive colour
scaled by the same k (REA on the object builder and the material uniforms).
The menu's salve has c = 0; one of `exanima02`'s has `0xEE0000`, a share of
0.0044, nearly spent.

## Props (`3DE10000`)

`u32 count`, then one chunk per prop (`3DE10100`):

```
u32  flags
char object[16]       an Objlib entry
f32  matrix[12]       3×4 placement (cm); replaces the object's root transform
u32  parent           1-based prop index, 0 = level root
u32  ?
sub-chunks            0x3DE0EC00, 0x3DE0ECAC, 0x3DE0ECDB
```

The sub-chunks change nodes of the object before the level uses it:

```
3DE0ECAC: char name[16], u32 ?, f32 matrix[12]     3x4, translation cm (68 bytes)
          then sub-chunks: 3DE0ECAC / 3DE0ECDB records for that node's children
3DE0ECDB: char name[16], u32 word, u32 count, f32 positions[count][3]  cm
3DE0EC00: u32 count, u32 ?, then count 76-byte records:
          char name[16], u32 ?, f32 matrix[12], u32 children,
          u32 descendants, then the descendants' records (0x4c bytes each)
```

`0x3DE0ECAC` holds the node's frame in the level (its world matrix, as
the exporter writes it for each body part): the importer copies it over the
node's world matrix, derives the node's local rotation from it and the
parent's world matrix (the object's root, already at the placement, or the
node of the record it is nested in; the local translation is left), and
then applies its own sub-chunks to that node's children. Every exanima01
record matches the placement composed with the model's own local
transform to within 1 cm, so read as a local transform each node would
land 45–90 m away; `0x3DE0ECDB` replaces a mesh node's
position-stream elements when `count` equals the stream's count (and
copies `word` onto the node's copy of a soft-body record, not traced). A
record looks its node up from the node it applies to (the object's root at
the top level): that node for an empty name, else its first direct child
whose 16-byte name matches exactly; a record whose node is missing is
skipped with its sub-chunks (REA on the importer's two record readers).
The positions reader leaves its cursor at the record's start, so it never
applies nested records. Shipped: 7 939 transform records, about 40 % of
them carrying nested ones (sizes 68, 144, 220, 296, 448, …), none with an
empty name, their word always 0; 85 position records (ten levels; a
banner's stored drape), word 0 and no trailing data; no `0x3DE0EC00`.
Every exanima01 record resolves, and its 14 position records match their
meshes' counts (`shipped_props_keep_their_placement_overrides`). Exarust
parses all three into `PropAttachment` trees and applies them when the
prop spawns, before its bodies register: transforms on the model's nodes
(the record's frame seen from the node's parent at the placement, so the
node's frame in the level is the record's),
positions by rebuilding the object's model from its file with the new
elements (normals recomputed from them, cached per distinct set), and an
`0x3DE0EC00` tree's named entries under the prop's root (each entry's
subtree follows its stored descendant count). A placed object (`DB01`,
below) carries the same records, which Exarust also applies.

The reader keeps the original's sub-chunk registry: `ChunkHandlers` holds
tag→handler entries in registration order (the first tag wins). In the
original's registry mode (set by particular loaders) every node's
sub-chunks go to the registry instead of the reader's own sub-chunk loop;
root chunks never do. `Scene::parse_with` is that mode when a handler is
registered; `Scene::parse` and an empty registry read as before. The game
registers none.

All 79 935 props in the 29 retail levels name existing Objlib objects.

**Flags** (REA on the original's prop reader): `flags & 0xB80000` replaces
those bits of the object's root node (`Prop::NODE_FLAGS`). **`0x80000`
places the prop static**: every node under it is marked too, so none of its
rigid bodies registers and its meshes are level collision (`Prop::STATIC`).
`0x100000` and `0x200000` are the node visibility rules above, applied to
the object when it is a root of the level's list. Shipped: 0 ×76 045,
`0x80000` ×3 883, `0x100000` ×2 (arenao1's lanterns `lantern a01 mb`: their
light is off), `0x180000` ×1 (exanima03's `beddouble`, which has no light),
`0x200000` ×4 (an arenao1 lantern and arenao3's three `brazier xaa02 01`:
the light or fire is off by day); never `0x800000`. All seven are roots
with no prop under them. `0x3DE0EC00` holds, per child node, a name and
a matrix that replaces the child's local transform (an articulated prop
posed in the editor); no shipped prop or level carries one.

## Level and set naming

- Story levels: `exanima01..08`, `exanima67` (+ `_c1`, `_sw` variants),
  `exanimac1`; arenas: `arena`, `arena1..7`, `arenae`, `arenahub`,
  `arenao1..5`; `menuscene` is the title scene.
- Base bodies: `humanbase`, `ogrebase`, `golembase`, `demona01base`,
  `skelbase`, `wraithhabase`, `gobblerbase`, … with `*morph.rfc` morph sets.

## Writing chunk trees

Status: **verified** (REA on the original's level exporter, its chunk
framing, node, mesh, light, body, prop, object and character writers, the
two database writers and the texture-name helpers; synthetic round trips
through Exarust's reader). The original writes a visited level back into a
chunk tree to keep it in a save; `exa_formats::rfc_write::Exporter` does
the same over a plain description of the scene (`ExportScene`), in file
units (cm) and version `0x3D23`.

**Framing.** A chunk opens with its tag and a zero size word; closing it
stores the bytes written after the size word. A chunk can be taken back out
whole (tag included) when nothing was written into it. List sizes inside
meshes are stored as count − 1 (−1 for an empty list); the writer's buffer
grows in 512-byte steps, which changes nothing in the output.

**Walk.** The scene root's children are walked in order; a top-level group
(class `0x11`) is walked through, its own node not exported. A node with
flag `0x1000` (owned by a prop or object) is skipped with its subtree. A
node with neither flag `0x40000` nor class 1 is unmarked and skipped with
its subtree. The others are marked exported (`0x1000000`) and sorted:
`0x10000000` characters, `0x2000` props, `flags & 0x7000 == 0x4000`
placed objects, the rest scene nodes, numbered 1, 2, … as they are found.
A mesh node (class `0x89`) adds each part's material name, lowercased, to
the material list unless the list or a shared library already holds it.
Then props and placed objects are numbered after the scene nodes, the
first prop taking the **last scene node's number** (n nodes: props from n,
not n + 1). Characters keep the number they held, and the walk does not
descend into a character: the nodes under it keep their flags and numbers
and are not written. A scene node's parent
counts only when exported (and not owned); its data source is the exported
node sharing its data with the lowest number below its own, if any.

**Root chunks**, in order: `u16 0xAFCF`, `u16 0x3D23`; `3DED` when there is
a grid; `BA00` when the list is not empty; `3D000000` with the scene
nodes; `3DE10000` with the props; `DBC0` with the placed objects;
`CAC00001` with the characters; `EC00DC00` when the export is the game's
whole scene and the record's first word lacks `0x100`; then the caller's
own chunks.

- **Grid**: wall-set count and names, floor-set count and names, width,
  height, the words 0 and 600, planes A, B and C.
- **Materials**: `u32` count of the list, then one `BA01` (lowercased name,
  payload from the scene's library) for each listed material the library
  holds: the count includes the ones it does not, so a file can promise
  more materials than it stores. Two export switches edit texture layers
  of kind `0x10` (word at 32 of a layer whose slot bits `0x0FFF0000` are
  set): one renames the texture to `<stem>_rfi` (from the last `.`, or the
  name's end, cut at 16 bytes), sets the kind to `0x40` and records the
  pair (lowercase `<stem>.rfi`, new name) once per session; the other,
  only without the first, gives the name the extension `.rfi`.
- **Scene node**: chunk tag by class (`0x2000` → `3D01`; 1 → `3D01`, 3 →
  `3D08`, 5 → `3D06`, `0x11` → `3D0A`, `0x41` → `3D0C`, `0x89` → `3D03`,
  any other `3D01`); header: name, `flags & 0x7CF9FFFF`, `flags2 &
  0xFFFFFF70`, the data source's number (or 0), then the parent's number
  and the local matrix when the parent is the root (0) or exported, else 0
  and the **world** matrix; half extents, centre, radius, the tail word. A
  node with a data source stores nothing more. Otherwise the body:
  - mesh: render word `& 0xFFFFFF00`; streams − 1 (counting only saved
    streams: format bit `0x1000000` leaves one out); per stream id, format,
    count − 1 and the elements (32, 4, 8 or 12 bytes for format bytes
    `A4`, `B4`, `F2`, `F3`; none for others); `3DC0`: 0, vertices − 1,
    parts − 1, per part 0, first and last vertex and the material name
    (`_Default` without one), maps − 1, per map its key and one index per
    vertex (u16 below 65 535 vertices, u32 from there); `3DC1` when there
    are triangles: 0, triangles − 1, the corners, per part first and last
    triangle, then `3DC2` (a byte per triangle) and `3DC3` (a word per
    triangle) unless the switch that drops them is set;
  - light: flags, colour, **1.0**, multiplier, intensity, radius (cm), the
    unread value, softness; two spot values when `flags2 & 0x300 = 0x200`;
    a zero word and three values when `flags & 0x30000`;
  - voxel light: 0, colour, 1.0, intensity, radius, 0;
  - `3D08`: another node's number and a word.
  Then, under node flag `0x10000`, the attachment by the top byte of its
  class word: `0x10` a rigid body `3DD0B001` (class, mobility, rest
  points, masses, friction, 1.0, 0, group mask, last word; `CD00` spheres:
  0, count, records; `DDB0` links: count, records up to the first with flag
  `0x400000`, the count patched to those written; `DDB3` sounds), `0x60` a
  cloth marker `3DD0C001` (one word), `0xA0` an emitter `3DD0E002` or
  `3DD0E004` (one value; with another kind the original closes a chunk it
  never opened, which Exarust refuses). A body that holds its links as
  barycentric weights (body flag `0x10000`) stores each point as the
  weights over the rest points (Σ wᵢ·restᵢ, summed in order) and each
  parent point less the body's centre, the parent's own weights over the
  parent body's rest points under link flag `0x10000`. A mesh then writes
  the chunk it kept whole and its `3D0CEC05` GI points (spacing, count,
  points); every node writes a `3AC1` per keyframe controller on its
  translation (`0x3AE2`, mode, duration, last index, keys; a track
without keys stores −1 and no keys).
- **Props** `3DE10000`: count, then per prop `3DE10100`: `flags &
  0xB80000`, name, local matrix, parent number (0 unless exported), tail
  word, and part records for its owned children: `3DE0ECAC` for a body
  (name, the attachment's word, world matrix), `3DE0ECDB` for cloth (name,
  word, particle count, particles), nested under their parents. A child
  whose attachment is neither ends its siblings' records.
- **Local database** `DBC0`: when the level's object database has a
  record, `DBDB` (magic `0xDBAC0D09`, (n + 1)·16, the table, the data) and
  `DBCD` (its strings); then `DBCE`: count, per object `DB01`: id,
  placement word, `flags & 0xB80000`, local matrix, parent number (the
  reader's slot), tail word, part records.
- **Characters** `CAC00001`: count; `CECDDB00` (magic `0xDBACCD00`) when
  the level's character database has a record; per character `CAC0CA00`:
  record id, then for a class-1 node its local translation, heading,
  condition and its stored bytes; otherwise (body x, floor y, body z),
  heading, condition and: dead (`0xA00`) the pose tree `CAC0EB00`
  (per part matrix, word, count of children of class `0x12xxxxxx`, those
  children; a part of kind `0x18` writes none); else outside a save the
  pose tree when the state's bit `0x10` is set; in a save `CACE0F77` (home,
  heading, 0) for the character AI whose record kind has `0x1000` under
  `0xFF00` and whose skip byte is clear, then in AI mode 1 the pose tree
  and `CAC0EA00` (state, value, 0), otherwise the pose tree under bit
  `0x10`.

The save game's own placement writer (`write_character_state`) differs:
a dead body stores `CAC0E100`, every part's matrix then the two held
items' (identity for an empty hand); a save adds the AI home, in mode 1 the
flat pose and the motion state, and `CAC0EC00` with the body's running
powers: a count, then each power's own record (taken out again when none
wrote; see [SAVES.md](SAVES.md#running-powers)). The level export's
character walk writes no running powers.

**Converting a loaded level back.** `rfc_level` builds the exporter's
scene from a section the reader decoded: `level_scene` writes every node,
then the props (their part records as owned children), the placed objects,
the placed characters, the grid, the section's material library, the local
object database and its strings, the character database and the
environment, at `whole_scene`. The records the reader drops are scanned
separately (`LevelRaw::scan`): the material payloads, the object database
and string bodies, the environment record, and the character database body
(the characters section's `CECDDB00`), which a written section needs because
its placements name records by id. Three round-trip rules follow from the
format: the header mask clears a node's saved bit `0x40000`, so a converted
node marks itself saved again (the walk skips non-plain nodes without it);
`_Default`, the name the writer stores for a part with no material, reads
back as no material rather than a phantom library entry; and a legacy flat
pose has no bone tree to write, so the conversion refuses it instead of
guessing a hierarchy. A mesh's GI points keep the 40 cm lattice spacing
every shipped point chunk carries (the reader keeps the points only), and a
free keyframe track's stored mode word is not kept and becomes 0.
`exa_game::level_transition::exported_level_section` is the save's one call:
it converts a loaded section and writes it again with the save switches and
the story settings gate, for storage in the save package under the level's
locale name.
