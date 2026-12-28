# Debugging bodies

Tools that show and measure what the body solver does
([formats/RSQ.md](formats/RSQ.md), Physical body): an overlay of every
simulated character body and every awake prop body, a readout of one
body's joints, a per-joint trace, a shove for the props near the player, and
controls to pause, step and slow down the simulation. They cost nothing
measurable while off: their systems wait behind run conditions, and the
only per-frame work is a check of their keys.

## Quick start

```bash
# The duel with the overlay on; F5 over the opponent inspects it.
exarust --debug-bodies --opponent play arena
# A limp body falling and settling, a quarter as fast.
exarust --debug-bodies --limp --sim-speed 0.25 character
# Every joint of both fighters for a minute, in a CSV.
exarust --opponent --joint-trace joints.csv play arena
# Shove the tableware on arenao1's tavern table (the table itself is level
# geometry), seen beside the table: the log says how far each moved once
# all sleep again.
exarust --no-gi --no-supersample --size 960x540 --at 11.2,4.5,12.8 \
  --camera 10.2,8.2,12.2,-135,-32 --shove-props 60 --frames 450 \
  --screenshot shoved.png play arenao1
# A blow and the get-up, repeatable tick for tick: run two builds and
# compare the traces whose first tick and blow row match.
exarust --fixed-frames --shove 60 --trace t.csv play arena
# Freeze the duel the moment a link opens 1 cm past its slack, and keep a
# picture of it from the side.
exarust --debug-bodies --opponent --pause-on-stretch 1 \
  --camera 5.5,1.3,4.5,90,-6 --screenshot fold.png --frames 30 play arena
```

In `play arena`, which has no opponent's start, the duellist stands 2.5 m
in front of the player, facing it (`--at` moves both); in an arena match
it takes the ring's other slot.

## Debug commands

The original has a named debug-command registry: units register a name and
a handler, a line is split at its first space, the command is matched with
ASCII case ignored, and the handler gets the rest. Two commands are
registered: `cshd` (reload the shader programs) and `msm` (smooth a
scene's meshes). The settings file's `KeyDef` lines hold lists of such
lines; Exarust runs them one per frame, which is a guess. A binding is a
shortcut of the root task: it fires when its key reaches the root's key
slot (from the game view, a game screen, the main menu or the settings
form) with its modifier held, and only the best binding for a key runs
(the most required modifiers held, the earlier on a tie). `exa_game::commands`
is that registry and queue; `exarust` registers `cshd`
(`exa_render::shader_reload::reload` asks the asset server to reload the 12
embedded shaders) and `msm`, whose handler only logs: the subdivision itself
is the model view's `--msm`. Example:

```
shift+S: cshd; msm
```

## Flags

| flag | effect |
|---|---|
| `--debug-bodies` | start with the overlay and the readout shown |
| `--joint-trace <file.csv>` | write every joint of every simulated character body after every 83 Hz tick ([columns](#joint-trace)) |
| `--pair-trace <file.csv>` | write every contact between two body parts that each 83 Hz tick's body–body detection found ([columns](#pair-trace)) |
| `--corpse x,y,z` | in play mode, a dead human (a new record, in underwear) lies down here (metres); repeatable. Unlike a level's placed dead it has no saved pose, so it is built standing and falls limp. For contacts with corpses outside the story levels, e.g. `--corpse 0,0,3.4 --press W@150-420 play arena` walks the player over one |
| `--trace <file.csv>` | the body trace in the retail probe's columns ([formats/RSQ.md](formats/RSQ.md), the foot contacts' states and anchors among them), then Exarust's own (the sleep countdown and state, the frame, the blend and hold, the clip clock's `rate` this tick, its `progress` and `clip_end` (1 on the tick its end test fires), the ankles), the condition word in hex (`0x300` getting up), the swing: `swing_rate` (frames the attack's clip ran this tick), `strength` (P) and `attack_flags` (the state word in hex: `0x2` stalling, `0x10` released, `0x10000` chained, `0x80000` no Remise), and last the locomotion ([Movement](#movement)): `loco_flags`, `moving`, `free_walk`, `yaw`, `heading`, `turn_rate`, `align`, `speed`, `reach`, `stop`, `goal_x`, `goal_z`, and the body's step: `step`, `step_balance`, `step_long`, `step_x`, `step_z`, `step_queue`; character bodies only |
| `--trace-all` | with `--trace`, every simulated character body is traced, the player's among them (by default only the player's when there is one), e.g. to follow a duellist's distance from the player across `root_x`/`root_z`; the rows of a tick follow the simulation's query order, the same in every lockstep run of a scene (two runs' whole files compare byte for byte; `context/tools/determinism_grid.sh` runs 2–4 identical scenes in one grid and compares them) |
| `EXA_ARCHETYPE_TRACE=1` | (environment) logs every character body whose components changed in the simulation's world, each tick, in the order the bodies moved (`archetype trace: tick T body E row R gained [...] lost [...]`): the trace's rows follow that order, so a run whose rows come in another order shows here which component's insert or removal moved its bodies in another order (the spawn watch's removal, before the bridge applied values in entity order) |
| `EXA_ORPHAN_TRACE=1` | (environment) logs every `ChildOf` inserted with a parent its world does not hold, in the frame's world and in the simulation's, with the child's components (`orphan trace (simulation): 3510v0 takes ChildOf(2731v0), which this world does not hold; it carries [...]`), before Bevy's relationship hook drops the link with its "relates to an entity that does not exist" warning: an entity one side parents to a node only the other side holds shows here. E.g. `EXA_ORPHAN_TRACE=1 ... --opponent-powers 0x201,0x401 --undying play arena` names the arc voxel light the frame parents to the duellist's shock arcs |
| `EXA_ENTITY_TRACE=1` | (environment) logs every entity of the frame's world the first frame it is seen, in index order, with its components (`entity trace: frame F 1234v0 [...]`): two runs of a scene whose `--trace` `body` column differs diff here to the first id that took another entity (a resource first inserted when a load finished, before `exa_physics::resource_hold`, or a spawn racing another). Bulky (about 1,500 lines in the arena duel) |
| `--shove <frame>` | a body blow to every simulated character body at that frame after the load |
| `--shove-props <frame>` | in play mode, at that frame after the load, a blow to every prop body within 3 m of the player (1.5 m/s away from it and 1.5 m/s up); the log counts them and, once all sleep again, says after how many ticks and how far each moved (a body that fell out of the world counts as settled). Props meet the level and, through the pairs, every other body: they knock into each other, and one landing on a table that is itself a body (exanima01's tables) rests on it |
| `--sim-speed <f>` | run the simulation at this speed (0.25 is a quarter as fast), from the end of the load |
| `--schedule-ambiguities` | logs, as the fixed step's schedule is built, every pair of systems that touch the same data with no order between them (Bevy's ambiguity report, as a warning), in the fixed step, in the brains' chain (`exa_ai::BrainChain`) and in the frame's `Update` and `PostUpdate`. Grep it for a set or a system to check that a new system is ordered against what it shares data with. The brains' tick runs its chain as one exclusive system, which the report pairs with every unordered system; the chain's own data was checked with its systems in the fixed step (none unordered) |
| `--sim-boundary <file>` | once the loading screen is gone and the fixed step has run 200 more ticks, writes every component and resource type that a fixed-step system (the fixed schedules, the character tick, the brains' chain) and a frame system both access, grouped by direction (`sim→frame`, `frame→sim`, `both write`, `both read`) with each side's readers and writers, and lists each side's whole-world (exclusive) systems, then the simulation-side types the bridge does not carry yet ("Bridge coverage"). The map of what the simulation thread has to hand across; it follows the code, so retake it after a change, with `--no-sim-bridge` (it reads the frame's schedules) |
| `--no-sim-bridge` | keeps the fixed step's schedules in the frame's world. By default they run, with the character tick and the brains' chain, in the simulation's own world behind the lockstep copy bridge (`exa_physics::sim_bridge`). At the start the log lists the moved schedules and any type the moved systems, their run conditions or their query filters touch that no plugin registered (`simulation bridge: N types the moved systems touch are not bridged`; a debug or test build stops there, a play build skips such a system with one warning), and once each component the simulation's entities carry unbridged, with the components beside it. Every 1000 steps it logs the copy's cost (`simulation bridge: X us a step copying …`) and each side's costliest types. `EXA_BRIDGE_ALL=1` copies every value every step, changed or not: a run that differs from the default tells a change the bridge missed. `EXA_BRIDGE_WIDE=1` sends the hierarchy and transforms of every frame entity again, not only of those the simulation holds (`SimShared`): a run that differs tells an entity the narrowing left out. With the narrowing, the hierarchy types' digests differ between one world and the bridge by design; compare the rest with `SKIP=Transform,ChildOf,Children,Name digcmp.py` |
| `--sim-digest <file>` | after every fixed step, one line per bridged type: step, body tick, type, values, hash of the values (entity ids left out, sorted). Run once with `--no-sim-bridge` and once without, both with `--fixed-frames --hold-loading`, and compare the files step by step (`context/artifacts/2026-10-30-simthread3/digcmp.py`); types that print hash maps or follow the frame differ between any two runs. `EXA_DIGEST_DUMP=<step>` or `<first>-<last>` also writes every value of those steps. Behind the bridge a second file, `<file>.frame.tsv`, digests the frame's copy after each step's copy out (a difference in both files comes from the simulation or what it was given; one only in `.frame` from the copy back) |
| `--spectate` | enters the controls' spectate session after the load: the player is not steered, a double click on a character makes the camera follow it, a double click elsewhere frees it (log `spectate: the camera follows …`) |
| `--hold-loading` | kept for old scripts; game time now always holds while the loading screen shows (the frames' own clock too; the fires the GI waits for run their settle ticks at once behind it), as the original's load holds its clock. The fixed step itself never runs behind the loading screen (`exa_game::sim_control`), and the level's colliders join the world in the order they were handed out, so two `--fixed-frames` runs of one scripted scene tick alike from their first tick without this flag |
| `RUST_LOG=exa_game::hand=debug` | the hand's state each time it changes (what it holds, whether the item cursor is full), every press's pick and outcome, the lifted part's place and target and the dragged grab point each frame. With `--fixed-frames` a scripted grab repeats tick for tick, e.g. the corpse drag `play arena --opponent --undead-opponent 100 --fixed-frames --frames 560 --cursor 545,210 --press Tab@150,W@160-250 --drag-at 572,368>720,480@300-420` (the player walks up to the corpse, then drags it); compare runs with `OTHERS=1 context/artifacts/2026-10-30-simthread3/diverge.py` on their `--joint-trace` files. Behind the bridge a frame write to a body or mechanism that was not posted logs "the frame changed … without posting it" once per type |
| `EXA_FRAME_EXECUTOR=single` | (environment) runs the frame's `Update` and `PostUpdate` one system at a time in the schedule's order, so frame systems that touch the same data with no order between them run in the same order every run: tells a difference that comes from frame thread timing from one that does not |
| `--sim-lockstep` | steps the simulation in lockstep with the frame's fixed loop, one step per fixed tick, the frame waiting for it. By default the simulation runs free of the frame, as the original's thread: its own 12 ms real-clock step (83 Hz), asleep while the loading screen, a menu, the splash, or the creator shows or the game clock is paused, the frame's packets taken before each step and the step's packet applied by the frame without waiting; the frame draws between the last two steps at the original's render fraction (one step behind the clock, as lockstep draws). `--draw-trace <file.csv>` writes the player's drawn pelvis, the camera and the fraction each frame, a smoothness check (`context/artifacts/2026-11-06-simloop/smooth.py`). Not tick-identical to lockstep by design (the real clock decides the ticks a frame sees). The log shows `simulation free: N steps, X ms of backlog dropped, Y ms paused` (simulation side) and `simulation free (frame): N steps applied over M frames, at most K in a frame, G gaps` (G must stay 0) every 1000 steps, and which frame writes met a newer simulation write (`dropped` for drawn copies, `applied` otherwise). `--fixed-frames`, `--sim-inline` and `--no-sim-bridge` keep lockstep (scripted runs repeat tick for tick only when the frame drives the steps); `--sim-free` is kept for old command lines. The pause key holds it, the step key takes one step while it is held, and the speed keys scale its clock (Exarust's debug controls: the original's loop reads the real clock unscaled) |
| `EXA_HELD_TRACE=1` | (environment) every 12 body ticks, each held weapon whose holder attacks logs its first part's origin, the blade's tip (origin plus its length along the item's y), its part state, layer and group words, whether it sleeps, the nearest part of another fighter's body (the blade segment's distance to that part's origin, the part's layer and that body's root), and the yaws of the holder's frame forward, of the way to that foe and of the blade (`held-trace`): tells a swing that sweeps away from its foe from one whose contacts are filtered, e.g. `EXA_HELD_TRACE=1 --hurt-casters 0.5 --undying --frames 2200 play exanima67` with `--at -177.4,-3.65,36.1` (the shaper's summoned demon) |
| `EXA_FORCE_TANGLE=<ms>` (environment) | every fighter whose body tick comes at or after that game clock breaks a tangle once (the Break Tangle clip starts as if its counter had passed 60; the log says `is made to break a tangle`), to watch what the tangle break holds: the attack executor starts nothing out of a stall while the clip plays, and `RUST_LOG=…,exa_game::player=debug` logs each held request (`attack held at T ms: Break Tangle plays`). E.g. `EXA_FORCE_TANGLE=3000 --press LMB@170-400 --frames 600 play arena --opponent` |
| `EXA_SIM_TIMING=1` | the fixed step's schedules' wall time, summed and logged every 1000 steps (`simulation step timing (ms a step …)`), in lockstep and free mode. The step's systems run one at a time on the simulation's own thread; `EXA_SIM_EXECUTOR=multi` runs them on the shared task pool again (a debug aid) |
| `EXA_BRIDGE_WRITES=<type name part>` | free mode: logs the first 20 frame writes of that type that met a newer simulation value, by their first differing `Debug` text (which field the frame changed); the log every 1000 steps also counts frame values sent after a newer simulation write (`dropped` for drawn copies, `applied` otherwise) and those only touched (not sent) |
| `--sim-inline` | runs the simulation's own world (`exa_physics::sim_app`) on the frame's thread instead of its `exa-sim` thread, in lockstep with the fixed step; with `--sim-lockstep` (or `--fixed-frames`) it runs on its thread in lockstep. In lockstep and the log says `simulation lockstep (Thread\|Inline): N steps, M mismatches` every 1000 steps (M must stay 0) |
| `--frame-digest <file.csv>` | one row a frame past the loading screen (frame 1 is the first, as the offscreen runner counts them): hashes of the cameras, the lights, the drawn meshes (places, tags less their light-list slot, light lists), the surface materials (parameters and which maps are loaded), the images (sizes and formats), the GI state and warm-up, and whether the texture loader and the content stream are idle, entity and asset ids left out. Two `--fixed-frames` runs of one build compare column by column with `context/tools/frame_digest_diff.py a.csv b.csv …` (the first frame each column parts); `EXA_FRAME_DIGEST_DUMP=F1,F2` lists those frames' items in full (`<file>.fNNNNN.txt`) to diff |
| `--fixed-frames` | every frame advances game time by exactly 1/60 s, whatever it took, so the clips played by frames, the frame counts of `--shove`, `--press` and `--click`, and the ticks each frame runs repeat from run to run. Loading still takes a real time, so the tick a body is built and the frame the load ends can move by a few: two runs whose `--trace` starts on the same tick and whose blow lands on the same row give the same rows, and two builds compare row by row (only the `body` column, an entity id, may differ between builds; two runs of one build give the same ids: the startup's systems run one at a time with this option, and the resources' entities are held, `exa_physics::resource_hold`). In a grid quadrant it also drops the host's forwarded mouse and keys (only scripted input reaches the game): the player's aim follows the cursor's ground point, so a resting host mouse made runs differ. The load also waits, with no time limit, for every character to be dressed and every body and limb tree to be built, so two runs of a scripted scene (story levels included) tick alike from their first tick  Its pictures repeat too: each new pipeline variant is compiled in the frame that asks for it (compiled on the task pool, a mesh needing a new variant, a bloodied skin or a power's effect, was left out of the frames until the compile ended), and offscreen the frames are read back in lockstep (the render world waits for the GPU at each frame's end, so each frame reaches the frame file exactly one frame later and its loading flag and counter repeat); `EXA_OFFSCREEN_SHOTS=F1,F2` makes an offscreen game save those frames past the loading screen itself (`<frame file>-fNNNNN.png`), the exact frame however fast the runner polls. Background jobs are waited for when a frame polls them (texture decodes, collider, limb-tree, GI, navigation, terrain, dressing and icon builds; `exa_physics::job_wait`), the content stream finishes what was posted before its pump, and the load's frame budgets are lifted, so a result lands in the same frame and the loading screen lasts as many frames in every run |
| `--pause-at-tick <n>` | pause at the end of body tick `n` (the `tick` column of both traces, counted from the start, the load included; see below) |
| `--pause-on-stretch <cm>` | pause at the end of the tick in which a link of a body first goes this far past its slack; the log and the readout name the body, the part and the link |
| `--pause-after-jet <n>` | pause at the end of the `n`th body tick after the tick that first finds a blood jet started (a bleeding blow's, or `--debug-spray`'s), to catch a jet in flight ([Wounds](#wounds)) |
| `--pause-on-hit <n>` | pause n ticks (at least 1) after the tick in which the player's first blow lands, for a picture of a landed punch or cut; the log names the tick and the struck bone |
| `--pause-after-collapse <n>` | pause n ticks (at least 1) after the tick in which a killing blow first starts a body's collapse (its condition `0x800`), for a picture of the collapse that long after the blow (83 ticks is 1 s; death comes on the 250th); the log names the body and the tick ([formats/RSQ.md](formats/RSQ.md), The collapse) |
| `--press key@frame,...` | press keys or mouse buttons at frames counted from the end of the load (`.`, `[`, `]`, `Tab`, `Esc`, `Enter`, `Ctrl`, `Shift`, `F1`–`F12`, a letter, a digit `0`–`9`, or `LMB`, `RMB`, `MMB`), e.g. `.@400,.@401,F8@500`; each is released the frame after; `key@a-b` holds it from frame a and lets it go at frame b, e.g. `RMB@60-400`. A letter or digit is also typed (lower case), so a focused text field takes it |
| `--versus` | set the versus lobby's flag, which Exanima 0.9.5 never sets: the arena page shows VERSUS, which switches the mode word to `0x1010` and opens the creator with READY; READY finds no lobby form and does nothing. E.g. `--versus --press F1@100,Down@115,Down@125,Enter@140,Down@160,Down@170,Down@180,Enter@190,Enter@220,A@250,Enter@270,Enter@310 --click-at 90,32@235 level exanima01` at 1280 × 720 (the name field at 90, 32) logs `creator: READY of "a" … no lobby form is registered; the creator stays` |
| `--click frame,...` | click the left mouse button at frames counted from the end of the load (the same as `LMB@frame` in `--press`): with `--weapon` in an arena fight, which starts in combat mode, the player attacks unattended |
| `--object-click F[d][l],...` | play mode: at frames counted from the end of the load, click the placed container nearest the player as the hand would (`exa_game::object_click`, the reach gate skipped): `F` a single click (its item card, at once or after the card delay, at the pointer), `Fd` the double click's interaction (the container popup opens, a consumable is taken), `l` sends it as a hit on plain level geometry at the container's box centre, so the point search finds the object. The log names the container, its distance and the hit (`object click script: …`); `RUST_LOG=exa_game::object_click=debug` adds each click's outcome. E.g. `--cursor 640,360 --object-click 60,120d,200ld --screenshot chest.png --frames 140 play exanima01` |
| `--level-change level@frame,...` | in play mode, change level in process at frames counted from the end of the first load (loading frames do not count), e.g. `arenahub@300,arena1@600,exanima01@900`; each level logs a `level census` line (entities, level roots, players, physics bodies and colliders, meshes, images, materials) when it is in, 120 frames later and when it is left, so a run that comes back to a level shows whether the change leaks; `reset:level@frame` changes behind the original's world reset (a session start, a save load, an arena round), which clears the weapons' blood list and every weapon's stain, where a plain entry is a door's change |
| `--debug-portal-use <frame>` | in play mode, at that frame after the load the player runs the level portal's use with no level change: the `_PrtlDisp` dissolve burst seeded over its body parts and `portaluse01` at 0.6 (logged: `portal use: … N particles over M nodes, portaluse01 voice …`); the burst lives 0.5 s ([RENDERING.md](RENDERING.md), Level portals) |
| `--debug-exit <frame>` | in play mode, at that frame after the load the player crosses the level's first exit zone with the portal bit (else its first exit zone), as stepping into it does (logged: `debug exit: the player crosses …`): the game flow's level exit with its save, and with the portal bit the portal use and the long transition |
| `--camera x,y,z,yaw,pitch` | in play mode, a fixed camera there instead of the chase camera (metres, degrees), for unattended shots; with `--fov` |
| `--cursor x,y` | in play mode, the cursor stays at this window point (logical pixels, from the top left) whatever the mouse does: the world cursor, walking to the cursor and combat facing use it ([UI.md](UI.md), World cursor) |
| `--health yellow,red` | in play mode, the player starts with this yellow and red health (a human's full health is 0.25), e.g. `0.176,0.226` for the retail reference shot of the health bar ([UI.md](UI.md), Health bars) |
| `--give id,id,...` | in play mode, the player starts with these items in its pack, given as to a character whose pack is not open (logged: "give: the player … carries […]"), e.g. `--give 474` for the key token that lets the player through the `exanima06` gate's alarm zone (logged: "alarm zone at … carries pass 474 and crosses it") |
| `--sync-content` | no content stream thread: the item icons' models and a loaded save's player body are built on the main thread where they are needed (logged: "player spawn: N ms on the main thread"); without it the stream logs "content stream: character 0x1 built on the stream thread in N ms" and "icon: … came from the content stream" |
| `--story-session` | in play mode, the level runs as a story-mode session with the story hook (logged: "a play level is running as a story-mode session"): a dead player with red health of at least 0.01 is knocked out and revived five seconds later (with the golems' alarm return while an alarm is armed), one with less dies to the end menu; without it a play level runs as a practice session with no hook |
| `--new-game story[:N]` | in play mode, once the first load has ended and a player stands in it, a new story from background N (0 the unknown one, the default; 1 to 3 the knight, proctor and villager) starts through the flow's story start and session begin, as the creator's BEGIN starts one (logged: `new game: a story from the … background begins through the session begin`): the session's new slot (with `--save-dir`, in that folder), `exanima01`'s load and the story's later saves. The play level's player is the created character (unless one was committed) and is despawned. `--new-game arena` is refused (exit 2): the arena career starts at the creator's commit, so use `--open-creator arena`. E.g. `--save-dir /tmp/scratch --new-game story --debug-exit 600 play exanima01` leaves the new story's slot and its level-exit save in the folder |
| `--fell-player <frame>` | in play mode, the player collapses at that frame after the load as a blow that empties its yellow health starts it (red health kept): with `--story-session` the story knock-out and revive follow. E.g. `--story-session --fell-player 1500 --at 10.5,0,65 --press W@400-560 --frames 4200 play exanima06`: the gate's golems wake, the player falls, and the revive sends them home ("… goes home to …", "alarm return: 2 guardian(s) sent home; the player … is put at (700, 2, 6900) cm") |
| `--fell-nearest <frame>` | in play mode, the living character body nearest the player collapses at that frame after the load as `--fell-player`'s does, whatever its race (the log names it: `fell nearest: … m from the player`), then dies. E.g. `--at 69,0,40 --fell-nearest 900 --frames 1500 play exanima07` fells the ghoul by the table |
| `--heartbeat` | in play mode, the low-health heartbeat may play in any level (the original plays it in story mode only, so never in the arenas) |
| `--undying` | in play mode, the player's yellow and red health are refilled to the most after every frame's blows and every body tick, so long scripted fights (`--opponent`) run on while the player stands idle; a single blow from full health can still kill |
| `--arena-fell <frame>` | in play mode on an arena level, every arena opponent (a scene body off the company's side) drops dead at that frame after the load (condition dead, health emptied, no collapse), so the match tick ends the round and the arena end screen opens; e.g. `--opponent --arena-fell 300 --frames 600 play arena1` |
| `--feral <f>` | in play mode, the player's record has feral level f (0 to 1): it spawns with a feral character's stats and rule bits (logged: "player: feral …, rule bits …, most energy …"), so blows take nothing from its red health and their red share comes off yellow ([formats/OTHER.md](formats/OTHER.md), Applying damage); its most energy is 1 − 0.1 f, its head loose |
| `--flat-floor` | in play mode, the player spawns with the state word's flat-floor bit `0x1000`, as the original's lying spawn (its player spawn's mode 2, taken by its character viewers) assigns it: the feet routine stands every foot on a floor at 0 without probing, aims the pelvis 10 cm under its standing height, skips the legs' relaxation and the leg IK, and the thighs splay 5° (logged: "player: flat floor …"; with `RUST_LOG=exa_physics=debug`, "feet mode: Walking -> FlatFloor"). Nothing clears the bit |
| `--kit-use clean\|repair:ID@FRAME,...` | in play mode, at each frame after the load a cleaning brush (`0x34d`) or repair sphere (`0x48c`) is released on the player's pack entry naming `ID`, as a kit dropped on it in the inventory (logged: `kit script: …`; a marked template's copy `kit: item … becomes its own record …`; with `RUST_LOG=exa_game::use_cursor=debug` each `kit write`). E.g. `--save-dir D --give 1,2147483651 --kit-use clean:1@200,repair:0x80000003@240 --save-at 1500 play exanima01`, then `--save-dir D --load-slot 1:save --press I@300 --item-card 0x40000002@350 play exanima01` shows the repaired trousers' card read from the save's world tier |
| `--double-click ID@FRAME` | in play mode, at that frame after the load the item is put into the pack and its entry's double click runs, as a second left press on it in the inventory (logged: `double click: … use …, class …`). E.g. `--press I@300 --double-click 0x44d@350 play exanima01` opens the Diviner's Deck reading |
| `--shop-buy ROW` | with `--open-hub-window shop` in `play arenahub`: stock entry `ROW` is dragged into the buy basket and the trade confirmed through the window's own press, release and click, the window closes and the bought copy's card opens at the pointer (logged: `shop buy script: …`, `hub shop: copy …` with the copy's condition bytes) |
| `--drag-at x,y>x,y@F[-E]` | a scripted left drag: the button is pressed at the first window point (logical pixels) at frame `F`, the pointer moves to the second by frame `E` (30 frames on by default) and the button lets go on the frame after; for the item panels' drags (the trade window's panels, the loadout form's views; logged: `hub shop: drag of …`, `loadout kit: the drag ends …`) |
| `--perks a,b,...` | in play mode, the player has these perks (names as the character records give them, case aside: `remise`, `feint`, `fend`, …; an unknown name stops the launch): Remise chains a held side attack into the other side's past 0.8 of its clip, Feint renews a released swing ([PLAYER.md](PLAYER.md), Combat mode); the log names them |
| `--still-opponent` | `--opponent`, but the duellist stands its ground: it faces the player and takes its stance (by its distance, [PLAYER.md](PLAYER.md), The combat stance) but never walks or strikes; with `--at` it shows the stances at a chosen distance |
| `--opponent-powers id,...` | `--opponent`, with the duellist knowing these powers (ids as for `--powers`): its combat state weighs them with the AI's advice and casts through the AI front ends. E.g. `--opponent-powers 0x602 --at 0,0,4` lets it take the Long Door when the player stands behind it within 3 m (the log says `long door …: the grid answers …`); `--opponent-turn 180` starts it turned away, so it does before its reaction delay runs out |
| `--opponent-turn <deg>` | `--opponent`, with the duellist starting turned that many degrees from facing the player (default 180) |
| `--opponent-race <n>` | `--opponent-brain`, with the duellist's brain made from race byte n while its body stays human, so it installs that race's contact sense: 18 the Golem Suit's standard sense (it rates the player a friend), 16 the golem guard's ally sense; the perception logs at info each contact a sense starts or stops tracking |
| `--arena-match <id>` | in an arena level, `--opponent` laid out as the original's match template `<id>` (1 duel, 2 doubles, 3 skirmish, 4 fray, 5 reserve, 6 pugilism, 7 elimination, 8 challenger, 9 captain, 12 brawl, 13 valiance, 14 valour): the player takes the company's first place on the arena's spawn spot and a duellist stands on each opponent's place, all facing the spot; the company's other entrants and the beast are not spawned. The match tick logs each round's end ("arena match: round 0 won -> state 4"); with `--opponent` alone the match is a duel ([formats/OTHER.md](formats/OTHER.md), Arena matches) |
| `--arena-level <n>` | the arena match's rank, the generated opponents' character level (default 0); with `--arena-match` |
| `--arena-tier <n>` | the arena match's gear tier, the generic opponents' outfit level (default 0); with `--arena-match` |
| `--arena-weapons <ids>` | the weapon object id each opponent in spawn order holds, comma separated (0 or a missing entry leaves the default sword); a career launch passes the drawn event variants here |
| `--debug-wound bone,radius_cm[,dx,dy,dz]` | a test wound on the player's or the character view's body ([Wounds](#wounds)); repeatable |
| `--debug-nav` | start with the navigation grid drawn ([Navigation grid](#navigation-grid)) |
| `--debug-lights M` | once, two seconds in, log every point light within M metres of the player (in a level view, which has no player, of the camera): name, position, linear colour, intensity, range, GI multiplier, vertical shaping and light-source state, plus the GI's base ambient per step and the scene ambient. Example: `--debug-lights 15 play exanima01` names the start room's pool light (intensity 60, shaping (0, 16)) and fill (intensity 0.1, GI multiplier 0) |
| `--no-torch` | in play mode, the player starts without the carried torch |
| `EXA_GI_DEBUG=1\|direct\|ambient` (environment) | lit surfaces show their raw voxel GI sample × 10 (`1`, any value but the two words), or the frame split in its two lights: `direct` leaves the GI ambient and reflection out, `ambient` the direct lights. The two add up to the full frame in linear light, so a retail capture can be fitted as a × direct + b × GI per channel to say how far the volume is off (`context/artifacts/2026-10-30-giwarmth/fit.py`): e.g. `EXA_GI_DEBUG=ambient --camera 0,5,7,0,-29.05 --fov 60 --size 1600x1080 level menuscene` against the retail menu |
| `EXA_SUBFRAME=0..3` (environment) | with supersampling on, the window shows one sub-frame alone (the pixel of each window pixel's 2 × 2 block at column `k & 1`, row `k >> 1`) instead of the resolve, with that sub-frame's own shadow and GI taps: edges show one sample's steps. Compare with the resolve and `--no-supersample`, e.g. `EXA_SUBFRAME=3 --fov 12 --camera -3.3,2.0,-0.05,90,-4 --frames 400 --screenshot sub3.png play arena1` (a lamp globe's edge against the wall) |
| `EXA_LOG_PROBE=<level>:<title>:<text>` (environment), `EXA_LOG_PROBE_FRAME=n` | logs that message through the engine's message hook (`exa_game::engine_log`) on frame `n` (default 30): level 4 or 5 shows the timed overlay in the top-left corner, 1 to 3 go to the status history, 6 and 7 open a message box, and every level but 5 rewrites `<user folder>/<project>.log`. A probe that draws before the level's bodies exist spawns the GUI canvas earlier, so every body id of the run is one lower (the values are unchanged). E.g. `EXA_LOG_PROBE="4:Script:Invalid role set." --frames 60 --screenshot overlay.png play arena1` |
| `EXA_TIMER_TRACE=1` (environment) | logs every record of the frame's periodic timer table (`exa_game::frame_timers`) that comes due, with the frame time: record 1 is the GUI timer (every 100 ms; the GUI screens show a delayed tooltip, step a held scroll arrow and delete closed forms only on its frames), an `ArenaRematch` record is the dormant auto rematch's. An arrow press that starts a repeat logs `gui timer: an arrow's repeat pushes the GUI timer 700 ms out`. E.g. `EXA_TIMER_TRACE=1 --size 1280x720 --debug-hint Primary --press I@200 --cursor 73,447 --frames 330 play exanima01` shows the tooltip on a GUI-timer frame |
| `EXA_LOCAL_REF_DEBUG=1` (environment) | local-reflection surfaces (`glsdark02`: lamp globes, hourglass, glasses) show their low-field read × 4 inside the GI volume, so the read and its push along the normal can be seen; the surface's own output then feeds back through the bloom. `RUST_LOG=…,exa_render::local_reflection=debug` logs each such surface's bounds centre as it spawns (`local reflection surface … at [x, y, z]`; in arena1 the globes stand at about 2.2 m on the walls), and `exa_render::post=debug` logs a size mismatch between the low field and the post chain's blurred texture (then nothing is copied) |
| `RUST_LOG=…,exa_render::gi_tag=debug` | when the GI block grid is set, logs how many surfaces take their block from a bounds centre that lies in another block than their origin (`GI cells: N surfaces, M in another block than their origin's`) |
| `EXA_FIRE_LIGHT=<f>` (environment) | every fire light is held at f × its template intensity instead of following its density and flicker (the flames keep running), so a still frame compares with an average of retail frames: the original's torches average 1.159 (a single frame ranges 0.7 to 1.6). E.g. `EXA_FIRE_LIGHT=1.159 EXA_GI_DEBUG=direct --camera 0,5,7,0,-29.05 --fov 60 --size 1600x1080 level menuscene` against 30 averaged retail menu frames (`context/artifacts/2026-10-30-firelight/`) |
| `EXA_VANISH_HOLD=<ms>` (environment) | every vanish's and Constant Displacement shell's own clock stops that many milliseconds after its first step (the powers' phases still run), so a screenshot taken any time later shows that moment of the shell, the blended body and its dithered shadow, whatever frame the load ended on. E.g. `EXA_VANISH_HOLD=400 ... --powers 0x10601 --debug-cast 0@60 --frames 200 play exanima01` catches the body half blended; `RUST_LOG=exa_game::thaum::vanish_live=debug` logs each step's entry, shown amount, body look and shadow dither |
| `--floor-torch x,y,z[,rx,ry,rz]` | in play mode, a lit torch (`torcha02`, its fire and light) lies on its side at this point (metres) once the player stands in the level, as the original's story start has it; three more values give its frame as X, Y, Z angles (degrees). For retail comparisons of exanima01's start room: `--no-torch --floor-torch 80.45,0.068,40.88,90,0,0 --camera 67.97,15.795,37.89,-96.1,-47.84 --fov 29.93 --size 1600x1080` frames the retail capture with the torch lying as retail's does, its head resting on the floor (the head's 6.8 cm radius puts the light 6.8 cm up) and the handle to its left. The earlier `80.45,0.2,40.88,99,0,0` left the head floating 6 cm above the floor (light at 11.7 cm), which roughly doubled the floor's direct light within 1 m of the flame (render at the retail window size with the retail FOV; do not squash a wider render) |
| `--fire x,y,z[,size]` | in play mode, a fire of this size (default 0.8, a brazier's flame with its bed) stands at this point (metres) from the load (logged: `--fire: a fire of size … stands at …`); repeatable. Its flame meets the bodies in the simulation's object stage: a body standing in it pushes the particles aside and a 0.35+ flame doses it (the burn); the bed's particles pass through. E.g. `--still-opponent --fire 0,0,2,0.8 play arena` |
| `EXA_MECHANISM_LIST=1` (environment) | once the level's sliding doors stand, logs every sliding leaf (`mechanism list: sliding leaf … of <placed id> at (x, y, z) m, fraction …, closed …, latched …, fast …, locked …`) and every lever (`mechanism list: lever … <id> at (x, y, z) m signals <target> and <second>`), so a scene can be framed on a lever and the gate it drives; then every 30 frames each awake sliding leaf's fraction and place (`slide watch: …`). E.g. `EXA_MECHANISM_LIST=1 --frames 100 play exanima01` lists the 37 portcullises |
| `--weapon-seeds a,b[,q]` | a factory `--weapon @name` (character view or player) is built from these two paint seeds (hex with `0x` or decimal) and quality q (default 200), as an item's weapon record gives them, instead of the recipe's defaults: picks a recipe's overlay (a fuller) or its gem setting for picture checks. The seeds that give each shipped recipe its overlays and gems print from `cargo test -p exa_assets overlay_parts_have_paint_regions gem_weapons_paint_their_alpha_and_refract -- --nocapture` (`overlay "sword_2ha1" part 3 with seeds …`, `gem-set "…" with seeds …`). held with the plain sword's class word. E.g. `--weapon @sceptre_a --weapon-seeds 0x51,0x0 character` (a gem-set sceptre) |
| `--open-hub-window <name>` | `play arenahub`: once the manager stands, open a hub window built from its control table: `manage`, `records`, `status`, `loadout` (the roster page), `hire` (the hire page), `dismiss` (the loadout form and its dialog), `yesno` (the board and the tourney forfeit dialog), `merchant` (the merchant's trade with its `Look for:` and `Rank:` options), `company` (the new career's company dialog and emblem form; `RUST_LOG=exa_game::option_forms=debug` logs every record's screen rectangle), `picker` (the colour picker on a white swatch), `nameless` (the company dialog with NEXT pressed on its empty name, which shows the "Company Name" message box), or `board`, `shop`; the log says `hub window <name> opens: Some((<window>, Rect …))`. Drive it with `--cursor`/`--press LMB@…`, e.g. `--size 1280x720 --open-hub-window records --screenshot records.png --frames 400 play arenahub` |
| `--hub-enter slot,...` | `play arenahub`: once the manager stands (and a `--hub-employee-kit` employee joined), the board's selected match begins with this lineup of company pool slots (0 the manager, 1 the first employee) through the board's own launch (fee, day count); without 0 the match is spectated: the log says `arena match: no entrant is the player's …`, then `spectate: session ended …` back in the hub. E.g. `play arenahub --save-dir /tmp/s --hub-employee-kit Ash:282 --hub-enter 1 --arena-fell 900 --arena-auto` |
| `--hub-arsenal id,...` | `play arenahub`: once the manager stands and the shelf facts are read, stow these items in the arsenal with no flags, each on its shelf's first box (the log says `--hub-arsenal: stowed (item, shelf) …`), so the loadout form's kit can be driven: `--open-hub-window loadout` logs `loadout kit: …` with the kit list, the shown box and each entry's centre, and a `--click-at x,y@frame` on an entry takes it onto the preview (an arsenal entry) or gives it back (a kit-list entry). At 1280x720 the clothing shelf button is at 990,34. E.g. `--save-dir /tmp/k --hub-arsenal 282,23 --open-hub-window loadout --click-at "909,553@150" --save-at 300 play arenahub` (282 lands at 909,553), then `--save-dir /tmp/k --arena-slot 1 --open-hub-window loadout play arenahub` shows the kit kept |
| `--hub-stash id,...` | `play arenahub`: once the manager stands, these ids join the hub stash (the log says `--hub-stash: the stash holds …`), so the arena save's promotion of the stash can be watched: a level-local id (e.g. `2147483649`, `0x80000001`) is promoted to a world id by the save (`world sync: the arena's stash, arsenal and staff promoted …`) and the load's tables give it back. |
| `--open-settings settings\|controls` | once loaded, open the menu (as F1 does) and the Settings form over it on that page; the log says `settings: the form opens at (w, h), unit u`. Drive it with `--cursor` and `--press LMB@…` (a press and its release land on the record under the scripted pointer), e.g. `--size 1280x720 --open-settings controls --cursor 664,163 --press LMB@30 --screenshot keys.png --frames 60 play arena` clicks the Forward key cell (GUI unit 4, the form at 423, 92) and grabs the "PRESS A KEY" screen; `--cursor 647,116` is the CONTROLS tab, `586,583` Apply, `706,583` Cancel and `751,240` the Music checkbox at that size. Without a settings file (`--no-settings`) there is no form |
| `--open-creator story\|story-all\|story:N\|practice\|expert\|arena\|recruit\|versus` | once loaded, open the character creator as the menu does: `story` the background picker (Left/Right or the pointer choose, Enter or a click confirms, Escape goes back; it offers the unknown background plus the ones the settings' unlock word has, so a fresh install shows one card, and the name and description show only once a card is hovered, as in the original), `story-all` the picker with all four backgrounds unlocked (debug), `story:N` the creator for background N (0 unknown, 1 knight, 2 proctor, 3 villager), `practice`/`expert` the practice creator, `arena` the new career's, `recruit` the arena recruit's and `versus` the versus one. The log says `creator: opens for screen mode m, game mode g, background b at (w, h), unit u`. Type a name (the NAME field takes the focus on a click), drag the pickers, then NEXT and BEGIN (story) or CREATE (practice) start the game with the record (`creator: commit …`, then `player: the created character …`). E.g. `--size 1280x720 --open-creator story:0 --screenshot creator.png --frames 120 play exanima01` grabs the appearance page with the preview |
| `--open-saves story\|arena` | with `--save-dir`: once loaded, open the saves' character screen as the menu's CONTINUE does (the slot combo box and its list, Previous/Next, Delete and its box, the toggle, BACK, CONTINUE). The log says `saves: the character screen opens for game mode g with n slots …` |
| `--load-slot N[:save\|:checkpoint]` | with `--save-dir`: once loaded, open the story saves' screen and CONTINUE slot N from it (the save first unless `:checkpoint`, as the screen's kind 1 then 2). The log says `saves: scripted CONTINUE of slot N`, then `save: story slot N loaded from …` and `player: the saved character …`. E.g. `--save-dir /tmp/s --save-at 300 play exanima01` makes slot 1, then `--save-dir /tmp/s --load-slot 1:save play exanima01` loads it |
| `--saves-press name,...` | with `--open-saves` (or `--load-slot`): press the saves' screen's buttons in turn, one every 120 frames while no reset box is up: `previous`, `next`, `delete`, `toggle`, `continue`, `back` and the delete box's `confirm`, `cancel`. The log says `saves: --saves-press …` with the slot index, kind (1 the save, 2 the checkpoint) and availability. E.g. `--open-saves story --saves-press toggle,continue` continues from the checkpoint; `--saves-press delete,confirm` deletes the shown slot |
| `--nav-refresh-moved` | a door or prop that comes to rest somewhere new refreshes the navigation grid under where it was and where it rests, so a door opened by the hand frees its doorway for planning; the original refreshes only where a lifted item is let go ([Navigation grid](#navigation-grid)) |
| `--debug-path x,y,z` | play mode: plan a path from the player's feet to this point (metres) with the planner, again whenever the player has moved a metre; log each plan and draw it ([Navigation grid](#navigation-grid)) |
| `--msm` | in the model view, every mesh smoothed once as the original's `msm` debug command smooths a scene (Loop subdivision, [formats/RFC.md](formats/RFC.md), Editable meshes), e.g. `exarust model CharExt "hair hula01" --msm` for the hair the creation scene smooths; warns of meshes with too many faces |
| `--bevy-sun-cascades` | the sun keeps Bevy's two cascades in terrain levels too, instead of the original's one fitted map, to compare the two ([RENDERING.md](RENDERING.md), Sun shadow fit) |
| `--weapon-blood <a>` | the player's or the character view's held weapon holds blood a (0 to 1) from the start, so its stain shows without a fight ([Wounds](#wounds)) |
| `--debug-spray bone,R[,dx,dy,dz]` | a blood jet from the player's or the character view's body part every second, as a bleeding blow of size R swinging along d would spray ([Wounds](#wounds)); repeatable |
| `--debug-arcs` | in play mode, the Shock power's arcs on the player's right hand, kept while the run lasts: they end at the level and shock other fighters ([THAUMATURGY.md](THAUMATURGY.md), In the game) |
| `--debug-barricade` | in play mode, a force barricade raised 2 m in front of the player once its body is up: it rises, ripples, shoves and knocks back bodies, and falls once the player is 20 m away ([THAUMATURGY.md](THAUMATURGY.md)) |
| `--debug-wisps` | in play mode, the constant displacement's wisps on the player's body parts ([THAUMATURGY.md](THAUMATURGY.md)) |
| `--kinesis-pick <frame>` | in play mode, from that frame after the load, as soon as the player's Kinesis (0x10209; its cast clip is action 0x23, which the motions name `Force Barrier`) runs, waiting up to 300 frames, it takes the nearest prop body within 5 m (not a held item), as the hand's pick hands it one; at the frame a player without a running kinesis has its active powers, cast id, hook and focus logged, and a kinesis that ends logs `kinesis ends: …` with its cause (a replaced cast clip logs `cast hook dropped: …`); the log says `--kinesis-pick: the kinesis takes …` and `kinesis: holds … under shell …`, and the prop floats in the held environment under its violet shell. E.g. `--powers 0x10209,0x20A --press C@120,Q@140 --kinesis-pick 200 --screenshot kinesis.png --frames 320 play exanima01` (a level with props by the start); add `2@400,Q@420` to throw it from the kinesis |
| `--powers id,id,...` | in play mode, the powers the player knows (ids in hex or decimal, e.g. `0x20206,0x401`), filling the bar's slots in that order: C opens the bar, a digit picks and Q casts through the real front ends ([THAUMATURGY.md](THAUMATURGY.md), In the game). Scripted: the first known power's slot starts chosen and a digit on the chosen slot unpicks it (the bar's select toggles), so cast slot 1 with `C` then `Q` (or `Q` alone): `--powers 0x20208 --press C@120,Q@140 --screenshot shell.png --frames 260 play arena` casts Force Shell (the log says `power cast 0x20208 from slot 0: result 1`, `force shell: aura entity …` and `force shell aura …: N skinned copies`) and grabs the violet aura on the player's body about 2 s in (the opening takes 1.2 s). A blast needs combat mode (out of it the controller asks the cast hook every tick, which ends the charge): `--powers 0x201 --press Tab@100,Q@140 --screenshot blast.png --frames 230 play arena` enters combat with `Tab`, casts, and the blast throws by itself about 1.2 s later (its charge passes 1 on the 101st tick); its ribbon is drawn once thrown. Add `--perf-log 5` to compare frame time with and without a cast |
| `--env-seed <n>` | the outdoor levels' preset draws (the load's preset and engine seeds and the preset's fresh-seed fallback) use the nonzero seed n (decimal or `0x` hex) instead of the clock (logged: `env seed: the outdoor sun and weather draw from …`), as `EXA_SCENE_SEED` does, so two runs of an outdoor level give the same picture; with `--fixed-frames` two runs of `arenao4` in one grid differ only at the noise floor (`exa-tool picdiff`). Zero is refused: it is the original's word for a fresh seed |
| `EXA_SCENE_SEED=<n>` (environment) | fixes the clock seed a level load draws the outdoor day and weather from, so two runs of an outdoor level (`arenao1`, `exanima01`) show the same light, e.g. to compare `EXA_TERRAIN_SETS=1` with the default terrain draw. Unset, every run of an outdoor arena draws a new day: one in six a night on `arenao1`–`arenao4` and three in seven rain, which look far darker than a clear day, so compare outdoor shots only with a fixed seed. On `arenao3`: `15` a clear noon (sun 0.86), `14` and `20` clear afternoons, `24` a rainy dusk, `2` a night |
| `EXA_TIME_SPEED=<days a second>` (environment) | the scene environment's time speed, which the weather tick advances the time of day by (the shipped game never sets it, so a match keeps the time its draw gave); the log says `EXA_TIME_SPEED: …` and every 120 frames `time of day … daylight …, sun towards …, sun light …, ambient …, fog …`. E.g. `EXA_SCENE_SEED=15 EXA_TIME_SPEED=0.02 … --frames 2400 play arenao3` runs a clear afternoon through dusk into the night |
| `EXA_TIME_OF_DAY=<0..1>` (environment) | after an outdoor arena's preset draw, the sun or moon is placed at this time (the draw's rain, clouds, fog and wind stay); the log says `EXA_TIME_OF_DAY: … placed at …` with the daylight, which body lights the scene (sun or moon), its direction, the light's colour and the sun light's shadow softness source. With `EXA_SCENE_SEED=15` on `arenao3`: `0.55` day, `0.70` dusk, `0.86` night (the moon about 33° up: the dark octagon on the arena floor is the shadow of the octagonal tower roof on the moon's side of the arena, and the light stripe the moonlight between two roofs' shadows; `--camera 0,60,0,0,-89` looks down on both) |
| `EXA_SUN_SOFTNESS=<c>` (environment) | the sun map reads this softness source instead of the sun placement's, so its filter radius and caster offset can be seen at a chosen softness ([RENDERING.md](RENDERING.md), Sun shadow fit); the log says `EXA_SUN_SOFTNESS: …`, and `RUST_LOG=…,exa_world::sun_shadow=debug` logs `sun shadow filter: radius … of the map, polygon factor …, units …` when it changes. E.g. `EXA_SCENE_SEED=15 EXA_TIME_OF_DAY=0.70 EXA_SUN_SOFTNESS=3 --camera 9,3,3,0,-89 --frames 200 --screenshot soft.png play arenao3`: the bars' shadows soften from 2 cm (source 0) to 8 cm |
| `EXA_SUN_FIT_TRACE=1` (environment) | in a level with a terrain, logs `EXA_SUN_FIT_TRACE: view …: the smallest sphere steps the sun map from … cm to a half extent of … cm, centre … cm` whenever a view's fitted half extent (the smallest-sphere radius in 200 cm steps with hysteresis) changes, so the fit and its solver can be seen running ([RENDERING.md](RENDERING.md), Sun shadow fit). E.g. `EXA_SUN_FIT_TRACE=1 --frames 300 play arenao3` |
| `EXA_RAIN_DRAW=0` (environment) | the rain is stepped and heard but its streaks are hidden, so two fixed-frame captures of a rainy seed (`EXA_SCENE_SEED=66` a stormy night on `arenao3`, `51` a stormy day) differ only by them |
| `EXA_RAIN_DEBUG=1` / `=2` (environment) | `1`: the rain streaks draw opaque magenta (their geometry, whatever the frame copy) and the effect logs its eye, box and vertex count every 120 frames; `2`: the streaks show the frame copy they read, times 4, or green in a view without one |
| `EXA_TERRAIN_SETS=1` (environment) | the terrain's composite sets are hosted, baked one block a frame and drawn from ([RENDERING.md](RENDERING.md), Terrain) |
| `EXA_CLOTH_CONTACTS=0` (environment) | turns off the level's cloth contacts (the sector's object stages), which are on by default since round 28 (exanima01: all 14 cloths asleep from the load, the stage about 1.6 ms a tick, 59 FPS on the RTX 3090). History: exanima01 ran at 14 FPS with them on in round 26 (RTX 3090), before round 27 ported the original's triangle pushes, countdown trade and push passes; round 28 replaced the guessed pins (every vertex held at 0.1 toward its rest pose) with the original's face-flag pins, and found the five stuck banners lying in a heap with the wall rings near the world origin: the level's saved cloth positions (and node transform records) are in the level's frame, and Exarust read them as local. The banners now take their positions from the level's frame and start asleep (their placement record's countdown, 0), as the original's do; the wall rings are still misplaced (a known divergence). A cloth at rest should fall asleep within 32 ticks (a body that pushes it hands it its own countdown, so a character keeps it awake up to 256 ticks and a sleeping prop never does), and a sleeping cloth only looks at awake bodies; a disabled body (an item on the cursor) takes no cloth body contacts. The stage gathers a cloth's static records after its step, from where the step left it, as the original's object loop does, so a fast move meets the wall it entered during the tick. The in-game check needs a real display (a headless X server's Vulkan surface offers no present mode); without one, `cargo test -p exa_world --release cloth_cost -- --ignored --nocapture` prints the stage's per-tick parts and total time and the checksum. Check: `EXA_CLOTH_CONTACTS=1 EXA_DEBUG_CLOTH=1 play exanima01 --perf-log 5` should show awake near 0 a few seconds after the load and the stage well under 2 ms |
| `EXA_HAIR_CLOTH=0` (environment) | keeps long hair rigid on the head; hair hangs as cloth by default since the cloth stage's part index (`exa_world::cloth_parts::PartCells`) re-buckets only the bodies whose `Ragdoll` changed since the last tick and reads only the cells around its cloths (exanima01 with hair on had held 54–59 FPS, the stage's `parts` about 1.6 ms a tick bucketing all ~4 800 bodies; CPU bench, 15 hairs among 4 800 sleeping bodies of ten parts: `parts` 3.2 → 0.08 ms a tick on the build worker, bit-identical particles). Check: `EXA_DEBUG_CLOTH=1 play exanima01 --perf-log 5` (hair on by default): the `cloth stage split` line's `parts` should read well under 0.5 ms (about 0.1 ms) with a few to a few dozen `bodies re-bucketed` (the awake characters and props, not thousands: thousands means something marks sleeping bodies changed every tick) and some hundreds of `parts gathered`; the stage's `parts` count per cloth and `bodies` are unchanged from before; `fixed schedule … a tick` should fall by about the old 1.6 ms of bucketing (below the old 6.4 ms of hair off), and the perf log should hold 60 FPS (p50 frame about 16.7 ms). History: hangs long hair as cloth (off by default: with it on, exanima01 still ran at 16 FPS after the cull — the cloth stage 3.8 ms a tick, the fixed schedule 12.5 ms a tick, four ticks a frame. Since round 30 the stage steps every cloth at once and writes the meshes once a frame instead of every tick (CPU bench, 15 hairs of 300 particles among 336 parts: 0.45 → 0.13 ms a tick, bit-identical particles); the switch stays off until the GPU check below shows the level near 60 FPS) (the two meshes of `hair hula01…05` and `hair husa02`). Each awake hair is offered only the body parts bucketed in the nine 6 m cells around its own, as the original's grid sector walks them (offered every part of the level, exanima01 fell to 16 FPS with the cloth stage at 8 ms a tick and `parts` about 108 300). A hair cloth uses the original's hair record (particle mode, two passes, 0.2 drag, no padding) and never sleeps below its head's body countdown, so a living character's hair stays awake, as in the original; a dead or sleeping body's hair sleeps. Check: `EXA_DEBUG_CLOTH=1 play exanima01 --perf-log 5`: the hair cloths show as awake cloths in the stage's log line, `parts` is the parts in the awake hairs' nine cells (hundreds to a few thousand, not about 7 200 per awake cloth), `bodies` is unchanged (a part the pre-test passes always lies in those cells); compare the stage's ms with `EXA_HAIR_CLOTH=0`. Round 30 check: `EXA_HAIR_CLOTH=1 EXA_DEBUG_CLOTH=1 play exanima01 --perf-log 5`: the `cloth stage split` line's `cloths` wall time should sit well under the CPU sum of `bodies + level + step` (the cloths run at once), `mesh write-back` should be about 15 meshes a frame and well under 0.5 ms, and `fixed schedule … a tick` set against the stage's ms shows what of the tick lies outside the stage (with hair off: about 9 ms over 1.4 ticks a frame, 6.4 ms a tick); the frame should leave the four-tick catch-up (the perf log's ticks back near 1.4) |
| `EXA_DEBUG_CLOTH=1` (environment) | once a second, logs the cloth stage's split per tick (`parts`: the body parts' cell index, re-bucketing the bodies changed since the last tick and gathering the parts in the nine cells around each cloth, with the bodies re-bucketed and parts gathered; `plan`: each cloth's frame, owner, carry into the frame and object-list re-bucket, in the list's order; `cloths`: the wall time of every cloth's contacts and step, which run at once, with their CPU time gathering bodies, gathering the level and stepping), the frame's mesh write-back (ms a frame, meshes written, ticks a frame) and the whole fixed tick's time (FixedFirst to FixedLast), so a cost outside the stage shows as the gap between the two; then the stage's per-tick means (time, awake, sleeping and skipped cloths, body parts offered (those in the nine 6 m grid cells around the cloth's own, less sleeping bodies for a sleeping cloth) and handed over (`bodies`: a padded sphere reaches the cloth's box), spheres kept and swept, the body stage's cloth-triangle tests, static records and own-node skips, level pieces, triangles and particle-triangle tests), then one line per cloth for the last tick (its named node, countdown, the squared velocity sum its countdown read with the two thresholds (`down <` counts down, `up >` counts up), particles, pins, time, the same counts and `pushed by [...]`: each body part that pushed it this tick, by its named node, entity and its body's countdown). A cloth whose countdown never reaches 0 is the cost: a countdown above 32 means a moving body (a character) is touching it; one stuck at 32 with bodies 0 is moving on its own (wind, the level); one stuck at 32 with a velocity sum above `up` and sleeping parts (countdown 0) in `pushed by` is being pushed back and forth by them. A banner should show pins (its hem) well below its particles; pins equal to particles means the file's face flags did not reach it (the 0.1 fallback) |
| `--physique x,y[,h,a,f,w]` | the character view's body (or the player's) and its apparel morphed by this physique: the two physique values, then height, age and feral level (0 when left out) and female when w is not 0 ([Physique](#physique)) |

## Movement

The movement decision is measured with `--trace` and scripted keys
([PLAYER.md](PLAYER.md), Movement; [formats/RSQ.md](formats/RSQ.md),
Movement decision). A light run that walks, stops, turns, jogs, runs to a
far cursor with Shift, backpedals and walks into the arena wall:

```sh
exarust --no-gi --no-supersample --size 960x540 --fixed-frames \
  --trace t.csv --cursor 480,40 --press W@100-250,D@400,D@430,A@520,\
W@650-700,Shift@650-700,W@800-900,A@800-900,RMB@1000-1150,\
Shift@1000-1150,S@1250-1300,W@1400-1700 play arena
```

The trace's last columns tell each tick's decision: `loco_flags` (hex:
`0x40` walking by the keys, `0x44` with the run bit after W + Shift, `0xc`
run and sprint latch with the mouse beyond 3 m and Shift, `0x70` the soft
stop braking, `0x42` backpedalling, `0x10`/`0x50` braking at a wall),
`moving` and `free_walk`, `yaw` and `heading` (degrees), `turn_rate`
(degrees a second: 120 for the standing quarter turn, 240 for a free walk
at rest, 300 in combat mode or with the mouse beyond 3 m, less over the
last 0.6 rad), `align` (the alignment, 0.4 to 1 moving), `speed` (cm a tick: 1.687 walking, 4.337
running, 1.476 backpedalling), `reach` (cm to the goal, 200 in free walk)
and `stop`: `moving`, `standing`, `braked` (a braking body under 1 cm a
tick), `arrived` (within 25 cm at 0.5 cm a tick), or the gate that held
it (`tired` after a blow until the energy is full, `cooldown`,
`stepping` during the interim combat footwork), then `goal_x` and
`goal_z` (cm, the request's goal: the look-ahead's end clamped by the
grid, or a soft stop's). Released, W walks on to its walk's key segment 0
or 4 (the `clock` column passes 0 or 40–50), then `0x70` and `braked`
about 30 cm on. On the third behaviour tick with a grid the log says how
far the spawn snap moved the player (`spawn snap:`).

## Attacks

An unattended attack: `exarust --opponent --sim-speed 0.25 --camera
4.2,1.4,0.6,90,-8 --press LMB@100-300 play arenao1` throws the unarmed
player's right straight at the duellist (held through the swing: a
one-frame press is a click, which checks it), seen from the side (an arena
fight starts in combat mode: Tab would turn it off). The log names each
attack: its moveset, the game time (ms, 12 a tick), how far left of the
facing the cursor was, the energy, the last attack tick and the cooldown
it waited; and "attack waits: energy …" when a standing request waits for
the energy to come back. With the chase camera and `--cursor` left of the
player (e.g. `--cursor 650,280 --press LMB@2`, before the body has turned
to the cursor) it is a left straight. A held button repeats the attacks,
330 ms after each one's last tick unarmed: `--press LMB@150-1500`. A press
of one frame (`LMB@100`) is a click: the button is up by the next tick, so
the swing is released and checked at once (the log: "attack released at
0.01 of its clip …: stall 0.300 a tick, stance at … ms", then "released
attack back to Cmbt - Idle"); hold the button to swing through. A double
click (`LMB@200,LMB@212`) releases the first attack and throws the
overhead at once ("… after a release"). With `--perks remise` a held side
attack chains the other side's past 0.8 of its clip (a punch after 55
ticks); a fighter struck mid-swing logs "struck mid-swing at … of its
clip: stall … a tick, … stance at … ms". The `--trace` columns
`motion`, `swing_rate`, `strength` and `attack_flags` give each attack's
length in ticks and its stalls.

Punches land from close: the duellist strikes from 1.2 m, where the
straight falls short, so step in (`W@100-1500,LMB@150-1500`), or stand a
still duellist close. Each hit's log line says whether a fist or a weapon
struck:

```bash
# A right straight landing on a still duellist 0.86 m away (chest to
# chest), paused three ticks after it landed, from the player's right
# (the button held, so the punch is not released).
exarust --still-opponent --at 0,0,-1.1 --camera 4.2,1.4,-1.0,90,-8 \
  --press LMB@120-200 --pause-on-hit 3 --screenshot punch.png --frames 10 play arenao1
# Held punches, a click, a double click and Remise's chains, traced.
exarust --no-gi --no-supersample --size 960x540 --opponent --perks remise \
  --trace t.csv --press LMB@200-600,LMB@700,LMB@760,LMB@772 play arenao1
```

The stances: the log names every change of the player's stance (with its
target's distance and the time since its last attack) and the duellist's
(with its distance and reach); `RUST_LOG=info,exa_combat::stance=debug`
also logs each clip the body tick switches to. `exarust --still-opponent
--at 0,0,6 --camera 8,1.3,2,90,-6 play arenao1` shows both fighters in
their guard 8 m apart, `--at 0,0,1.7` the duellist in its combat idle
while the player still guards (3.7 m), `--at 0,0,1` both in the combat
idle.

The log names the player's and the duellist's encumbrance at spawn, with
the run blend it allows and the step reach it leaves; `--outfit` gives the
player armour to weigh (`--outfit fptdhrnsa,fptdhelma,fptdlegsa`, a tourney
plate set: 0.625, run blend at most 0.8125; formats/OTHER.md, Encumbrance).

A body striking a character's limb hard enough to hurt it is logged at
info ("… bone b struck by …: impact …, damage …"). With
`RUST_LOG=info,exa_combat::impact=debug` every candidate impact is logged
first: the struck character's name, whether it lives and its condition,
the part, the striking body's name, bone, sleep state, countdown and
settling, and the pair's impact, squared travel, hits and push. A level's
corpse lies on its saved pose and sleeps after one tick, so it never falls
into place; the pair gate that keeps a body in its placed settling state
out of limb impacts is the original's.

The world cursor's shape changes are logged at debug level
(`RUST_LOG=info,exa_game::cursor=debug`), and its size once it is drawn:

```bash
# The red ring by the player's feet in combat mode, which the arena fight
# starts in (with --frames 3000 the duellist has killed the player, and the
# red arrowhead shows).
exarust --opponent --cursor 808,452 --screenshot ring.png --frames 200 play arena
# Running to the cursor: two amber chevrons pointing up the screen.
exarust --press RMB@60-400 --cursor 800,120 --screenshot run.png --frames 200 play arena
```

The player's health changes are logged at debug level
(`RUST_LOG=info,exa_game::hud=debug`, "player health: yellow …, red …"),
as is every repaint of the health bars with its fade
(`exa_ui::hud=debug`) and the tick a fighter's regeneration reaches its
full rate, 40 s after it was last held or hit (`exa_combat::regen=debug`,
"regenerates at its full rate"); a heartbeat's start is logged at info
level:

```bash
# The health bar as in the retail reference (yellow 0.176, red 0.226), the
# player stood so that the floor lies under the bars.
exarust --at 0,0,1 --health 0.176,0.226 --press Tab@50 --screenshot bars.png --frames 200 play arena
# The yellow refilling out of combat mode: wounded (0.085 of red 0.203),
# combat mode off at frame 50; about 40 s later the bar is yellow to 0.18.
exarust --still-opponent --at 0,0,1 --health 0.085,0.203 --press Tab@50 \
  --screenshot heal.png --frames 2500 play arenao1
# The bars fading out: combat mode off at frame 300, 1.2 s later at 60
# frames per second (frames, not seconds: a slower run shoots later).
exarust --at 0,0,1 --press Tab@50,Tab@300 --screenshot fade.png --frames 372 play arena
# The heartbeat after the duellist's first blow (about 2.7 s after the fight
# starts, in combat mode); its border pulses for 7 s, faint at the start of
# every 800 ms, so a shot can need a second try: the log says when it
# started.
exarust --heartbeat --opponent --health 0.06,0.25 --screenshot beat.png --frames 200 play arena
# A feral player in a duel: every hit's log line keeps red at 0.250 while
# yellow falls by both shares; the killing blow collapses it as usual.
RUST_LOG=info exarust --feral 0.5 --opponent play arena
```

A fall to death logs each step at info level with its body tick
(`exa_game::fall`: "screams as it falls", "is lost", "hears the pit",
"falls to its death"), and the kill plane "fell out of the world":

```bash
# The player dropped 200 m over the arena: lost about 45 ticks after it
# loses its balance, the pit and the fade 84 ticks later, gone 334 ticks
# after the loss (the trace ends there).
RUST_LOG=info exarust --no-gi --no-supersample --size 960x540 --at 0,200,0 \
  --trace drop.csv play arena
# Halfway through the fade (1.5 s of game time after the pit), paused.
exarust --no-gi --no-supersample --size 960x540 --at 0,200,0 \
  --pause-at-tick 300 --screenshot fade.png --frames 30 play arena
```

With `--pause-at-tick`, `--pause-on-stretch`, `--pause-after-jet`,
`--pause-on-hit` or `--pause-after-collapse`,
`--screenshot` counts its `--frames` from the pause, so the picture shows
the paused body:

```bash
# The player one second into its collapse, from behind it: with a fifth
# of a human's health (0.05 of 0.25) the duellist's first blow kills it.
exarust --no-gi --no-supersample --size 960x540 --opponent --health 0.05,0.05 \
  --camera -0.25,2.4,7.0,0,-42 --pause-after-collapse 83 \
  --screenshot collapse.png --frames 10 play arena
```

The traces start while the loading screen is still up (bodies tick from
the moment they are built; the log's `loading took` line marks its end). A
pause before then holds the loading screen, since the lighting waits for
fires that run on the game clock, until P resumes or the load's one-minute
timeout passes; the log warns of it. Pick a tick after the load.

## Keys

| key | in any mode |
|---|---|
| F3 | show or hide the overlay and the readout |
| F4 | draw every body, or only the inspected one |
| F5 | inspect the body under the cursor, or the next body when none is under it |
| F6 | show or hide the navigation grid |
| F7 | start every keyframe track of the level ([Keyframe tracks](#keyframe-tracks)) |
| F8 | pause or resume the simulation (the game's own keys, such as `P` for the power tree, are never simulation keys; a key bound to a game action goes to the game) |
| `.` | step one tick (pausing first if running) |
| `[` / `]` | slower / faster: ×0.1, ×0.25, ×0.5, ×1, ×2 |

Pausing stops the fixed step: the character controllers, the character
ticks (clips advance with their body's ticks) and the body solver, and
everything else on the game clock (Bevy's virtual time). Rendering goes on,
and the cameras run on real time, so a paused or slowed body can be orbited
(middle mouse in play mode, right mouse and WASD in the other views). The
bodies stay drawn where they were, between their last two ticks.

## The overlay

Drawn over everything, between the last two ticks as the meshes are, for
every character body and every awake prop body (the thousands of sleeping
props a level holds are left out; F5 picks only character bodies):

- each part's four particles (small crosses) and the six edges of its
  tetrahedron, thin and pale;
- each link from its point on the part to its point on the parent part:
  **green** within its slack (or at most 1 mm past it, the solver's
  softness), **yellow** up to 1 cm past it, **red** beyond; a link past its
  slack also shows its slack as a sphere around the parent's point, the
  room its point has;
- each pivot (a link without slack, every part's origin pin) as a cross in
  the same colours, with a segment when it has opened;
- a living body's link muscle anchors, faint cyan: where the clip's joint
  turn wants each link's point, with a line from the point to it;
- a living body's foot contacts: a line from each ankle to the anchor its
  foot is held at and a cross on the anchor, **aqua** while the foot
  touches (it grips there), **orange** while it is anchored (stepping to its
  stance spot), **grey** while it does not touch (walking, lying, or not
  yet on the floor) ([formats/RSQ.md](formats/RSQ.md), Feet);
- a white dot over the inspected body's head.

## The readout

The top-left panel shows the inspected body: the player's, or the one
picked with F5.

- The body: its `id` (the traces' `body` column), living or limp, its
  sleep state and countdown, support, energy, tone and balance, and each
  foot's state (hex, as the trace's `foot_*_flags`) and grip.
- The simulation: the tick, the speed, and whether and why it is paused.
- A row per part, by bone:

| column | meaning |
|---|---|
| total | the joint's turn from its rest, degrees |
| swing | the part of it that tilts the bone axis |
| twist | the part of it about the bone axis, signed (right-handed) |
| swing axis | the swing's axis in the part's own space |
| clip | how far the turn is from the one the clip asks for (a living body's) |
| range | the largest share of its slack any of the part's slack links uses (100 % at the joint's limit), and that link |
| pivot | how open the part's origin pivot is, mm |
| past slack | how far the part's worst link (pivot included) is past its slack, cm |

A row is yellow or red when its worst link is.

### What the angles measure

- The **rest** is the model's rest pose: each part's turn relative to its
  parent in the body model. The joint's **turn** is the rotation that takes
  the part from there to where its particles put it now, in the part's own
  space (posed = rest · turn).
- The **bone axis** runs from the part's origin (its joint) to the mean of
  its child parts' origins, or to its centre for a hand, a foot or the head.
- **Swing and twist** split the turn into a twist about the bone axis
  followed by a swing that tilts it: turn = swing · twist.
- The clip's turn is split the same way in the joint trace (`clip_*`).
- A joint's range is set by its links, not by angles: a link's point on the
  part must stay within its slack of its point on the parent. On the human
  skeleton, for example, each forearm has a link 12 cm out along its Z axis
  with 12 cm of slack, centred 60° round its Y axis from the straight arm:
  the elbow bends from straight (0°) to 120° about +Y on the right arm, −Y
  on the left, and the model's rest pose has it bent about 21°. A swing
  about the other way of Y, by more than the rest's 21°, is an elbow bent
  backwards, and its link reads over 100 % of range.

## Joint trace

`--joint-trace <file.csv>` writes one row per body part per tick, after the
solver, for every simulated body; a body in deep sleep is left out. Angles
are in degrees, lengths in cm unless named otherwise.

| column | content |
|---|---|
| `tick`, `body` | body tick since the start; the body model root's entity bits (the readout's `id`) |
| `player`, `living` | 1 for the player's body; 1 while the body has its muscles |
| `bone`, `name`, `parent` | the part's bone, its name, its parent part's bone |
| `total_deg`, `swing_deg`, `twist_deg` | the joint's turn from its rest, split as above |
| `swing_axis_{x,y,z}` | the swing's unit axis in the part's space |
| `anchor_error_deg` | how far the turn is from the clip's (living) |
| `clip_total_deg`, `clip_swing_deg`, `clip_twist_deg`, `clip_swing_axis_{x,y,z}` | the clip's turn from the rest, split the same way (living) |
| `worst_link`, `worst_gap_cm`, `worst_slack_cm`, `worst_excess_cm` | the part's link furthest past its slack (its place among the part's links, or `pivot`), its gap, slack and excess |
| `range_pct`, `range_link` | the largest share of its slack a slack link of the part uses, and that link |
| `pivot_gap_mm` | how open the part's origin pivot is |
| `shoved`, `shove_speed` | 1 when a blow (a hit or `--shove`) landed on the part in this tick, and its speed (m/s) |
| `sleep`, `countdown` | the body's sleep state (`awake`, `asleep`, `deep`) and countdown |
| `action`, `clock` | the body's clip and its clock (frames) |

A duel writes about 0.4 MB a second (36 rows a tick).

## Pair trace

`--pair-trace <file.csv>` writes one row per pair of body parts in contact
per tick, as the tick's body–body detection found them
([formats/RSQ.md](formats/RSQ.md), Contacts between bodies), after the
solver. A tick without contacts writes nothing.

| column | content |
|---|---|
| `tick` | body tick since the start |
| `body_a`, `bone_a`, `living_a` | the side that brought its spheres (the more mobile part): its body model root's entity bits, its part's bone (a prop's part index), 1 while its body has muscles |
| `body_b`, `bone_b`, `living_b` | the touched side, the same way |
| `own` | 1 when both parts belong to one body (a limp body's arm on its thigh) |
| `hits` | how many of A's spheres hit B's |
| `push_cm`, `deepest_cm` | the length of the hits' pushes summed, and the longest push |
| `x`, `y`, `z` | the mean touched point (cm) |

In `play arena --opponent` (the practice duel) the only contacts are a
body's own: the duellist's right hand on its thigh at the start (under
2 mm), the dead player's arms on its trunk and thighs after the kill (at
most 1 cm). With `--corpse 0,0,3.4 --press W@150-420 play arena` the
player's lower legs meet the corpse's thighs, chest and arms for 45 ticks
and wake it.

## Cost

Measured on the RTX 4000 without vsync, 3000 frames of the character view
at 800 × 450 without supersampling, GI or shadows (CPU-bound, about 340
FPS), two runs each:

| run | ms per frame |
|---|---|
| the build without the tools | 2.89, 2.95 |
| tools off | 2.90–3.04 |
| joint trace | 2.96, 3.01 |
| overlay drawn, readout hidden | 3.01, 3.05 |
| readout (Bevy UI text, about 1800 glyphs) | 3.78, 3.79 |
| overlay, readout and joint trace | 3.84–3.87 |

Off, the tools are within the runs' noise (under 0.1 ms). On, the readout
costs most of the 0.9 ms; in the arena duel with supersampling and GI
(GPU-bound, 59–66 FPS) no difference shows. The readout's rows are read ten
times a second while the simulation runs.

## Wounds

`--debug-wound bone,radius_cm[,dx,dy,dz]` paints a wound on the player's
body (play mode) or the character view's body, once it is dressed and its
skin bound, three frames later, with the painter wounds from hits will use
([RENDERING.md](RENDERING.md), Blood). The flag can be given several times.

- `bone`: the body part, by bone number (1–18) or by name: `pelvis`,
  `ruleg`, `rlleg`, `rfoot`, `luleg`, `llleg`, `lfoot`, `belly`, `chest`,
  `head`, `rshld`, `ruarm`, `rfarm`, `lshld`, `luarm`, `lfarm`, `rhand`,
  `lhand`.
- The contact point is the front of that part: of its visible meshes (the
  skin, or the garment over it), the vertex furthest along the way the body
  faces.
- `radius_cm`: the wound's radius (the original's is 30·R + 10 cm, R the
  blow's lasting damage on the part: 11.5 cm at the bleeding threshold,
  19 cm at R = 0.3).
- `dx,dy,dz`: how far the striking point travelled on past the contact
  point, in cm in the body's frame (+Y up, +Z the way it faces). Without
  it the wound is a ball; with it, a smear that runs on along the travel to
  the end of the mesh, as a blade's follow-through drags blood in the
  original.

```bash
# A chest wound and a cut on the left upper arm, close up.
exarust --debug-wound chest,20 --debug-wound luarm,12 \
  --camera 0.15,1.35,1.05,0,-8 character
# Blood running down from the belly over the braies and a thigh.
exarust --debug-wound belly,15,0,-40,0 --debug-wound ruleg,14,0,-30,0 character
```

The log names each test wound's contact point and, for every wound, how
many meshes it painted and copied and the copies' size. The tool costs
nothing without the flag (its system waits behind a run condition).

Wounds from hits log the same line seven body ticks after the blow; each
hit's line names the struck body, the body tick and the wound's size R
(it bleeds above 0.05). An unattended duel in which both fighters strike:

```bash
# The armed player (in combat mode from the fight start) holds the button,
# attacking again 426 ms after each attack's last tick; paused after the
# duellist's second blow, from the player's front.
exarust --opponent --weapon ub05ssworda \
  --press LMB@100-1400 --camera 1.3,1.7,3.4,135,-14 \
  --pause-at-tick 760 --screenshot hits.png --frames 20 play arena1
```

Each bleeding blow also names the blade that dealt it and the blood it
holds now ("blade … draws blood from wound R …: …"), and the first time a
weapon's blood passes 0.01 the log says how many of its meshes the stain
covers and the tip's height. `--weapon-blood` shows a stain without a
fight:

```bash
# The short sword soaked (blood 1): stained from the tip to below the
# guard; at 0.25 the stain ends 35 cm below the tip.
exarust --weapon ub05ssworda --weapon-blood 1 character
```

Each bleeding blow also starts a blood jet at the blow ([RENDERING.md](RENDERING.md),
Blood sprays); the log names it ("blood jet on … bone …: n droplets,
against a swing of … m/s"). `--pause-after-jet n` stops the simulation n
ticks after the first one, wherever the fight is by then:

```bash
# The duel, paused 12 ticks (0.14 s) after the first bleeding blow: the
# jet's first droplets fly off the struck part against the blade's swing.
exarust --opponent --weapon ub05ssworda \
  --click $(seq -s, 100 25 1400) --camera 1.3,1.7,3.4,135,-14 \
  --pause-after-jet 12 --screenshot jet.png --frames 20 play arena1
```

`--debug-spray bone,R[,dx,dy,dz]` fires a jet from the player's (play
mode) or the character view's body every second, once it is dressed and
bound, without a fight:

- `bone`: the body part, as for `--debug-wound`;
- the jet starts at the front of that part (as a test wound's contact);
- `R`: the size of the bleeding wound it stands for (over 0): 36·R
  droplets, 60 at most (R 1 sends 36, over 0.9 s);
- `dx,dy,dz`: how the striking point swung, in the body's frame (+Y up, +Z
  the way it faces; any length); the jet runs against it. Without it
  `0,0,-1`: a blow driving into the front, so the jet sprays out of it.

```bash
# A full jet from the chest toward the body's right, in the lit arena,
# 45 ticks after it starts.
exarust --debug-spray chest,1,1,0,0 --camera 1.3,1.7,3.4,135,-14 \
  --pause-after-jet 45 --screenshot spray.png --frames 20 play arena1
```

Droplets darken what lies behind them, so they show over bodies, walls
and floors and not against black. The tool costs nothing without the flag.

## Navigation grid

The level's navigation grid ([NAVIGATION.md](NAVIGATION.md)) is built when
the load ends; the log names its inputs and counts (`navigation grid:` and
`navigation grid built:`). `--debug-nav`, or F6 in any view, draws it
around where the camera looks:

- every floor cell within 8 m, a square 2 cm above its floor, 24 cm across;
- the lower layer green where its clearance is 0, through yellow at 180
  (the most a walker of size class 0 passes), red beyond;
- the upper layer (a floor over another: tables, galleries, bridges) cyan
  through blue, magenta beyond;
- cells with no floor, and open sky (wall tops, anything higher than 1.5 m
  under the level's grid top), are not drawn;
- the player's last line walk on the grid from its feet: the way asked
  faint (white the look-ahead, yellow a soft stop's goal, cyan a footwork
  step's target), the walk green when free and orange when blocked, with
  a ring at its end, and a magenta cross on a goal it walks to.

`--debug-path x,y,z` plans from the player's feet to the point with the
planner (`exa_world::nav::find_path_with`: size class 3, penalties doubled,
stopping at the goal's cell, the player's own footprint lifted while it
plans), again whenever the player has moved more than a metre, logs each
plan (`debug path from …`: points, cost, reached or ends short, then each
point) and draws it: yellow when it reaches the goal, orange when it ends
short, a ring at each point, a cyan cross at the goal. Nothing walks it.

The grid's refresh runs each fixed tick that has a rectangle queued
([NAVIGATION.md](NAVIGATION.md), The refresh in play). Lift an item that
raised the floor it stood on (a bucket or sack on a corridor floor) onto
the cursor and let it go elsewhere: with F6 on, the cells it was lifted
from turn back to flat green the next tick. A door swung open keeps its
doorway red, as in the original, unless the run has
`--nav-refresh-moved`: then a door or prop that has held a new place for
32 ticks (0.4 s) refreshes both places, so the opened doorway turns green
and NPCs plan through it.

`exarust --debug-nav --no-gi --no-supersample --size 960x540 play arena`
shows the arena's floor cut by its walls. Without a window, `exa-tool nav
<level> --png nav.png` builds the same grid, prints its counts and draws
both layers side by side, a pixel per cell (X right, Z down), shaded by
the floor's height:

```text
$ exa-tool nav exanima01 --png nav.png
exanima01: 640 × 800 cells, voxel 0 tops out at -22.10 m
inputs: 13384 meshes (4590297 points), 869 floor meshes, 20 terrain tiles; built in 236.29ms
columns by spans (0–3): [190963, 320141, 896, 0]
Lower: 219292 floors, 219225 passable (size class 0), 101745 open sky
Upper: 792 floors, 792 passable (size class 0), 104 open sky
```

## Keyframe tracks

Scene nodes can carry keyframe tracks that move them
([formats/RFC.md](formats/RFC.md), Keyframe tracks); the original starts
an object's tracks when the player uses it, and Exarust cannot use
objects yet. F7, in any view, starts every track of the level as a use
would: each start is logged at info level with the node, the mode it
plays in (the first start of a once track plays it in reverse) and the
node's position; `RUST_LOG=info,exa_anim::tracks=debug` also logs where
each ends. `exa-tool corpus tracks` lists the tracks of every pack (one
ships: the secret switch's brick in `exanima03`).

```bash
# The secret switch's brick seen from beside it, at rest, then sunk into
# the wall (slowed four times so the shot lands mid-press; the log says
# when it started and, with debug logging, when it ended 3 s of game
# clock later).
exarust --no-gi --no-supersample --size 960x540 --all-rooms \
  --camera -40.15,1.93,82.6,144,0 --screenshot rest.png --frames 110 level exanima03
exarust --no-gi --no-supersample --size 960x540 --all-rooms \
  --camera -40.15,1.93,82.6,144,0 --sim-speed 0.25 --press F7@20 \
  --screenshot sunk.png --frames 620 level exanima03
```

## Physique

`character Idle` previews one character. To reproduce a combination, use
`--human-seed N` in the human character view. This uses the arena generator
with level and outfit level 2. A supplied `--outfit` replaces the generated
clothes. `--physique` replaces the generated shape. Individual controls
then override just the requested fields, in any argument order:

| option | values |
|---|---|
| `--gender` | `male` or `female` |
| `--human-profile file` | `character` only: one saved v1 row; named controls and wardrobe still apply |
| `--body-fat` | 0…1, horizontal build coordinate |
| `--muscle` | 0…1, inverse vertical build coordinate |
| `--height` | 0 shortest, 0.5 middle, 1 tallest; record height is `1 − 2v` |
| `--age` | 0…1, appearance only |
| `--skin-tone` | two comma-separated picker coordinates, each 0…1 |
| `--hair` | 0 bald, 1…12 installed styles in pack order |
| `--hair-type` | `straight` or `wavy` |
| `--hair-colour` | three picker bytes, each 0…255, in hue/saturation/value order |
| `--hair-pigment` | `melanin,redness,white`, each 0…1. Direct optical override for hair, including portraits. Leaves the picker bytes, beard and profile unchanged. |
| `--hair-physics` | `on` for simulated locks or `off` to follow the head rigidly |
| `--hair-stiffness` | 0…1, return toward the styled rest shape; 0 by default |
| `--hair-damping` | 0…1, fraction of velocity lost in one second before the solver's global damping; default 0.5 |
| `--hair-drag` | 0…1, velocity blending toward the locks' mean per tick; default 0.2 |
| `--hair-gravity` | 0…2, gravity multiplier; default 1 |
| `--hair-passes` | 1…8, constraint iterations per tick; default 2 |
| `--hair-wind` | `x,y,z`, extra acceleration along world axes in m/s², each −20…20; default `0,0,0` |
| `--beard` | 0 off, 1…6 variants on a male human |
| `--face` | six 0…1 values: jaw width, cheek projection, nose projection, eye spacing, lip fullness and chin length. 0.5 is neutral. |
| `--wardrobe` | `casual` (V-neck, denim blue trousers, shoes), `workwear` (buttoned shirt, olive trousers, belt and boots), `classic` (pale shirt, waistcoat, dark trousers and shoes) |
| `--skeleton` | draw the active body hierarchy over the model: cyan right, orange left, white centre |

Fullness and muscle are visual labels for the two coupled picker axes.
They do not measure body fat percentage or strength. In the interactive
creator, drag the physique field, then use NEXT to reach APPAREL. Click
`+` to equip or `-` to remove. The available list is an Exarust selection
of basic clothes; named story backgrounds keep their preset kit. The last
requested garment displaces any earlier garment occupying the same bits
of a layer, unless a conflicting garment is locked. Separate layers can
coexist. A model without a wearable database entry is skipped with a warning.

```bash
exarust character Idle --human-seed 5489
exarust character Idle --human-seed 5489 --wardrobe classic --face 0.7,0.3,0.6,0.4,0.55,0.8
exarust character Walk --human-seed 12 --wardrobe casual --skeleton --fixed-frames --shove 20 --joint-trace joints.csv
exarust character Idle --gender female --body-fat 0.3 --muscle 0.8 --height 0.75 \
  --age 0.2 --hair 2 --hair-type wavy --hair-colour 65,185,40 \
  --outfit leathjac_a,trouser_a,boots_b
```

The seed generates facial variation independently of the wardrobe. The
six-value override replaces that variation. It changes the rest mesh of
the head, including the eye geometry, before skin binding. It does not
write into the two face words in a save. The viewer already runs the
18-part articulated body at 83 Hz. `--skeleton` reads the interpolated
joint frames, while `--debug-bodies` shows the underlying physics. Use
`--limp` for a passive fall. For clothing, `--outfit` takes precedence
over the preset's list, while the preset still colours recognised cloth.
The cuts are from the installed wardrobe. New recipes in `wardrobe.rs`
must resolve all items and pass `each_preset_fits_without_displacing_a_required_piece`.
Apply the woven material to fabric only, after the occupancy check; keep
leather, trims and skin separate. The default has no wardrobe override.

Placed characters take their records' physique; the bodies Exarust makes
without a record (the player, the duellist, the character view) keep the
model's body, which every weight at 0 leaves as stored
([formats/RFC.md](formats/RFC.md), Morph sets). `--physique` morphs the
character view's body, or the player's in play mode, and whatever they
wear. `exa-tool morphs` prints the shipped morph sets (landmarks, how far
each target reaches); `exa-tool morphs --records` the weights every placed
character's record gives them, with each weight's range.
`RUST_LOG=info,exa_assets::morph=debug` logs every morphed model built and
how long it took; play mode logs how long the level's characters' bodies
took.

```bash
# The default body, a tall slight one and a short broad one, dressed.
exarust --no-gi --no-supersample --size 960x540 --screenshot neutral.png character
exarust --no-gi --no-supersample --size 960x540 --physique 0,1,-1 --screenshot thin.png character
exarust --no-gi --no-supersample --size 960x540 --physique 1,1,1 \
  --outfit leathjac_a,trouser_a,boots_b --screenshot heavy.png character
```

### Hair motion

```bash
exarust character Walk --hair 2 --wardrobe classic --hair-physics on \
  --hair-stiffness 0.35 --hair-damping 0.8 --hair-drag 0.15 \
  --hair-gravity 1 --hair-passes 4 --hair-wind 4,0,0
exarust character Walk --hair 2 --wardrobe classic --hair-physics off
```

Use the animated character or play view. The static catalogue rejects motion
flags. With no flags the existing `EXA_HAIR_CLOTH` switch and asset defaults
apply. Setting a motion option enables the per-character override unless
`--hair-physics off` is present. The controls affect only the preview or
player. Extra wind acts independently of scene wind and gravity. It is an
acceleration, not a meteorological wind speed. The scalp anchors follow the
head; the degree of freedom increases over the first 6 cm along the mesh.
Only marked styles with unpinned particles can sway. Use `EXA_DEBUG_CLOTH=1`
for per-cloth statistics. The appearance row remains independent of motion.

## Human catalogue

With `EXANIMA_DIR` set, a debug build of `exarust`, Python 3.10+ and Pillow,
run `python3 tools/human_catalogue.py /tmp/opencode/humans` from the repository
root. `--binary` selects another build, `--font` selects a TTF, and `--resume`
reuses complete pairs from the same settings, profiles and build. Open the
resulting `index.html` locally. Keep generated files outside the repository.

The [portable crate](../crates/exa_human/README.md) defines the row format.
`perfis.json` links each example to its frames and row in `perfis.txt`. Save
one profile from the gallery to use it in the animated viewer:

```bash
exarust character Idle --human-profile F046.txt --wardrobe casual
exarust character Idle --hair 2 --hair-pigment 0.88,0.12,0.03 --wardrobe classic
exarust character --human-sheet F046.txt --size 560x600
exarust character --portrait-sheet F046.txt --size 800x424
exarust character --base-sheet F046.txt --size 560x600
```

Choose one source: an arena seed, a single portable profile, or a sheet.
Each sheet reads 1…12 rows. Multiply the width by the number of rows. The
orthographic body view uses a fixed floor and scale; portraits align on the
head pivot. `--base-sheet` draws the morph transfer surface as a solid-colour
mannequin, using position indices and area-weighted normals. It shows build,
height, sex and age without clothes, hair, face overrides or skin maps.
`--human-sheet` applies the palette to this same surface. `--portrait-sheet`
shows the textured face and hair. Animation and outfit choices apply to the
regular viewer.

The series sample one body slider per row, nine skin palette points and
five adult age settings with progressively greyer hair. Portraits show
all 12 cuts plus bald, both finishes on cut 2, sample colours, beard
options and face shapes. The colour series uses cut 2 and twelve picker
triples. Try `--hair 2 --hair-colour 0,0,255` for cool black, `12,9,55` for
coffee and `34,22,0` for dark brown. The middle body repeats as a reference. These
are visual comparisons; ages have no calibration in years.

## Surfaces and shadows

`--debug-column x,z[/x,z…]` (play or level view) logs, 30 frames after the
load, every mesh whose bounds cover each floor point (metres), lowest first:
its name path, its height range, the heights where the vertical line crosses
its triangles (`^` facing up, `v` down), its shadow-bias level, whether it
casts and into how many cached cubes, and its material's alpha mode and
shadow cut. It finds which surface darkens a floor: the broken-floor slabs
of exanima01's start room showed up 1–2 cm under the terrain.

```bash
exarust --no-gi --debug-column "81.74,37.45/80.34,40.1" play exanima01
```

`exa-tool corpus render-words` tallies every mesh's render flags (the
shadow-bias level and its bits, and the grid-refresh bit `0x100`) across
the packs, with examples, lists every mesh with the grid-refresh bit and
the `uw01_floor*` nodes ([formats/RFC.md](formats/RFC.md)).
`exa-tool corpus floor-nodes` lists every node whose second flag word has
the floor bit (`0x800000`, the only nodes the feet's Ground Query meets),
with a tally per pack (0.9.5: 875 mesh nodes, 818 of them library pieces),
and how many mesh nodes per pack carry `0x200000`.

## Map panel

F9 (Escape also closes it) opens a panel at the right edge of the level and
play views:

- the current view and map;
- switches that apply at once: point shadows, every room (no lids, no
  room hiding), the navigation grid (also F6) and the body overlay (also F3);
- every level of the installation (a `Resource.rpk` chunk tree whose
  top-level chunks hold a tile grid or placed props, 29 in 0.9.5), the
  current one highlighted, scrolled with the wheel.

Choosing a level restarts Exarust on it in the same view. The command line
is kept, less the flags tied to a place, a file or a scripted moment, each
with its value: `--at`, `--camera`, `--corpse`, `--torch`, `--screenshot`,
`--frames`, `--press`, `--click`, `--cursor`, `--debug-column`, `--shove`,
`--shove-props` and the `--pause-…` flags. On Unix the process replaces
itself, so a wrapper such as `context/tools/gpu_run.sh` keeps waiting on
it; elsewhere the new process starts and the old one exits. Settings that
apply only at load (`--no-gi`, `--no-supersample`, `--size`) carry over
through the command line.

While the panel is open the system pointer replaces the world cursor, and
mouse buttons and the wheel stay in the panel: a click on it does not
attack or walk, and the wheel does not zoom.

