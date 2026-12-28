//! Exarust launcher.
//!
//! ```text
//! exarust [--game <dir>] [options] level <name>          a level with its props and lights
//! exarust [--game <dir>] [options] model <pack> <entry>  one model
//! exarust [--game <dir>] [options] texture <name>        one texture (first light)
//! exarust [--game <dir>] [options] character [moveset/action]  the human body playing a motion
//! exarust [--game <dir>] [options] play <level>          walk the level as the player (WASD, Shift, right-drag)
//! exarust grid [grid options] <scene1> [scene2] [scene3] [scene4]
//!                                     one window split 2x2, each quadrant a separate game (`play <scene>`, or the
//!                                     scene's own words when it holds spaces); click a quadrant to give it the input
//! exarust grid-swap <n> <scene>       replace quadrant n's game in the running grid
//! exarust grid-shot <file.png>        save the running grid's window
//!
//! grid options: --size WxH (default 2560x1440), --game <dir>, --child-args "...", --child-fps n (default 60),
//!          --gpu-need MiB (default 4600, 0 off), --restart, --settings, --exit-when-done, --screenshot out.png, --frames n,
//!          --inject "click:X,Y@f;cursor:X,Y@f;KEY@f[-g];...", --socket path, --log-dir dir
//!
//! options: --camera x,y,z,yaw,pitch   start pose (metres, degrees)
//!          --at x,y,z                 play mode: start the first level here (metres)
//!          --corpse x,y,z             play mode: a dead human lies here (metres); repeatable
//!          --spawn-race n@x,y,z       play mode: a living character of race byte n stands here (metres), the first
//!                                     actor template of that race (a fresh record of the race without one); repeatable
//!          --torch x,y,z              a burning torch fire here (metres), e.g. to stand in for a held one
//!          --fire x,y,z[,size]        play mode (debug): a fire of this size (default 0.8, a brazier's) stands here
//!                                     (metres) from the load; repeatable
//!          --fov <degrees>            vertical field of view (default 45)
//!          --no-shadows               lights cast no shadows (for software rendering)
//!          --no-cube-lids             debug: the room's lid stays out of its lights' cube shadows (to compare)
//!          --no-sector-cull           debug: the scene's visible pass leaves the main view's list alone (to compare)
//!          --no-alias-links           debug: the scene's node passes skip the alias link tests (to compare)
//!          --no-sector-scissor        debug: surfaces seen through doorways are not clipped to the doorways' rectangle (to compare)
//!          --no-list-depth-bias       debug: decal and blended surfaces draw without the original's projection depth bias (to compare)
//!          --no-registration-order    debug: one blended state in one room keeps Bevy's distance order (to compare)
//!          --no-room-lights           debug: lights reach meshes in rooms they have no alias in (to compare)
//!          --bevy-sun-cascades        the sun keeps Bevy's cascades instead of the original's fitted map
//!          --no-gi                    no voxel GI (ambient from the environment cube)
//!          --no-supersample           draw at window resolution (default: 4× supersampling, as the original)
//!          --splash                   the original's start-up splash (the BME logos, about five seconds), then the main menu
//!          --gi-warm-up <steps>       GI steps run when a level loads (default 600)
//!          --size WxH                 window size (default 1600x1080)
//!          --window-at X,Y            window position (or EXA_WINDOW_AT; X11 only)
//!          --max-fps <n|auto>         hold the frame to n a second, or to the display's rate (off unless FPSLimit is set)
//!          --no-settings              ignore the user's settings files (see below)
//!          --benchmark                run the GPU benchmark and take its quality levels
//!          --screenshot <file.png>    save a frame and exit
//!          --offscreen <file>         a grid quadrant's game: no window, the cameras draw into an image of --size
//!                                     (default 1280x720) published to this shared-memory file each frame, input
//!                                     read from stdin, exit when stdin closes
//!          --frames <n>               frames to wait before the screenshot, after loading (default 90);
//!                                     without --screenshot, exit after n frames
//!          --ev <ev100>               camera exposure (default 6, lower is brighter)
//!          --all-rooms                tile-grid levels: show every room (no black for rooms the player cannot see)
//!          --limp                     character view: the body goes limp and falls
//!          --msm                      model view: every mesh smoothed once, as the original's `msm` debug
//!                                     command and its character-creation hair are (Loop subdivision)
//!          --race <n>                 character view: the body of race n (a character record's race byte)
//!          --physique x,y[,h,a,f,w]   character view and the player: the body (and its apparel) morphed by this
//!                                     physique (two physique values, height, age, feral level, female if w ≠ 0)
//!          --gender male|female       appearance overrides for character and play
//!          --human-seed n             character view: reproducible human and fitted outfit
//!          --human-profile file       character view: one portable v1 profile, optional outfit
//!          --hair-pigment m,r,w       melanin, redness and white fibre share, each 0..1
//!          --hair-physics on|off      simulate marked hair or attach it rigidly
//!          --hair-stiffness v         return to the original style, 0..1
//!          --hair-damping v           velocity loss over one second, 0..1
//!          --hair-drag v              follow the locks' mean velocity, 0..1
//!          --hair-gravity v           gravity multiplier, 0..2
//!          --hair-passes n            solver iterations, 1..8
//!          --hair-wind x,y,z          extra acceleration in world m/s², each -20..20
//!          --human-sheet file         character view: 1..12 adult v1 rows, flat palette on fitting mesh
//!          --portrait-sheet file      the same profiles, framed on the head
//!          --base-sheet file          untextured fitting surface, front and side
//!          --face j,c,n,e,l,h         jaw, cheeks, nose, eye spacing, lips, chin (0..1)
//!          --wardrobe <style>         casual, workwear or classic
//!          --skeleton                 show the simulated bone hierarchy
//!          --body-fat v --muscle v    visual build axes, each 0..1
//!          --height v --age v         short to tall, young to old, each 0..1
//!          --skin-tone u,v            the two skin picker coordinates, each 0..1
//!          --hair n --hair-colour h,s,v   0 bald, 1-based style; picker bytes 0..255
//!          --hair-type straight|wavy  strand texture set; --beard 0..6 selects facial hair
//!          --shove <frame>            a body blow to every simulated character body at that frame after loading
//!          --shove-props <frame>      play mode: a blow to every prop body within 3 m of the player at that frame
//!                                     after loading, away from the player and up; logs how far each moved once
//!                                     they all sleep again
//!          --mechanism-poke <frame>[,frame...]  debug: at each frame after loading, the hand pulls the nearest unlatched hinged door
//!                                     open by its handle for 2 s and turns the nearest lever to its other detent and
//!                                     holds it 1.5 s; their creaks, knocks, slams and signals play from the live steps
//!          --kinesis-pick <frame>     play mode: from that frame after loading (waiting for one), a running Kinesis of the player takes
//!                                     the nearest prop body within 5 m, as the hand's pick hands it one
//!          --outfit a,b,c             apparel for character/play (Characters.rpk entries), over the underwear
//!          --weapon <name>            weapon in the right hand (Objects.rpk entry; `+` stands for a space, for grid scenes)
//!          --weapon-seeds a,b[,q]     debug: a factory --weapon (`@name`) is built from these two paint seeds (hex with 0x) and
//!                                     quality q (default 200), as an item's weapon record gives them (picture checks)
//!          --opponent                 an armed duellist in play mode; practice and arena fights start in combat mode (Tab toggles it, left click attacks)
//!          --spawn-watch <ticks>      log each living body's pelvis height over its feet and its ground for this many
//!                                     fixed ticks after it spawns (default 120; exa_game::limp at debug level)
//!          --flat-floor               play mode: the player spawns with the state word's flat-floor bit 0x1000, as
//!                                     the original's lying (mode 2) spawn and its character viewers set it: the
//!                                     feet stand on a floor at 0 without probing and the thighs splay 5°
//!          --opponent-shield <m|any>  every duellist (the debug one and the arena's) carries this shield on its off
//!                                     arm (an Objects.rpk model, e.g. "Shield R01"; `any`: the first shield item whose
//!                                     model loads); a blade that meets it is blocked (logged "a block" at info)
//!          --shield <m|any>           play mode: the player carries this shield on its off arm (no torch then)
//!          --still-opponent           the duellist stands its ground: it faces the player in its stance but neither walks nor strikes
//!          --opponent-brain           the debug duellist also takes a level character's brain (its record's Npc, relations and
//!                                     id), so its perception, morale and hit reactions run as a level duellist's do, and
//!                                     its target pass decides the fight: in a practice level (`arena`) its Unaligned role
//!                                     rates the Unaligned player −100, so it engages once its hostility builds and keeps
//!                                     fighting; a story player holds no arena role, so there it stays calm and roams
//!          --opponent-race <n>        debug: --opponent-brain with the brain made from race byte n (the body stays
//!                                     human), so it installs that race's contact sense: 18 the Golem Suit's standard
//!                                     sense (the player is a friend), 16 the golem guard's ally sense
//!          --undead-opponent <frame>  the debug duellist takes the story's body rules (it may rise again) and collapses
//!                                     at that frame after the load; it dies, and 10 s later the AI manager's rule
//!                                     raises it knocked out and it gets up (logged at info: "dies", "rises", "revived")
//!          --arena-match <id>         in an arena, lay the match out as the original's template <id> does (1 duel, 2 doubles,
//!                                     3 skirmish, 4 fray, 5 reserve, 6 pugilism, 7 elimination, 8 challenger, 9 captain,
//!                                     12 brawl, 13 valiance, 14 valour): the player takes the company's first place and a
//!                                     duellist stands on each opponent's place; the match tick ends its rounds
//!          --arena-level <n>          the arena match's rank, the generated opponents' level (default 0)
//!          --arena-tier <n>           the arena match's gear tier (default 0)
//!          --arena-weapons <ids>      the drawn weapon variant per opponent, comma separated
//!          --arena-auto               the original's dormant auto-match switch: a round's end continues by itself and,
//!                                     4 s after the return to the hub, the last board match starts again with the
//!                                     company's combatants (a debug tool for unattended arena runs)
//!          --open-hub-window <name>   play arenahub: once the manager stands, open a hub window built from its control
//!                                     table: manage, records, status, loadout, hire, dismiss[:row], yesno (also board,
//!                                     shop, and arsenal, the arsenal view Manage Company's Arsenal opens)
//!          --shop-buy ROW             with --open-hub-window shop: click stock row ROW into the buy basket, confirm
//!                                     the trade, then open the bought copy's card at the pointer (debug)
//!          --manage-table STEPS       with --open-hub-window manage: Manage Company's tables take these pointer
//!                                     steps: drag:FROM:TO (roster rows, 1 the manager), roster:ROW or report:LINE
//!                                     (a double press), comma separated (debug)
//!          --board-table STEPS        with --open-hub-window board: the board's company and lineup tables take
//!                                     these pointer steps: roster:ROW / lineup:ROW (a double press), drag:ROW:TO
//!                                     (company row onto lineup row, 0 none), back:ROW (lineup row onto the
//!                                     company table), tab:N, winner:ROW; comma separated (debug)
//!          --shop-sell ID             with --open-hub-window shop: put item ID (hex with 0x) in the manager's pack,
//!                                     click it into the sell basket and confirm the trade (debug)
//!          --hub-emblem NAME          play arenahub (debug): the company's emblem is the named preset (klean)
//!          --hub-employee-kit NAME:id,id,...  play arenahub: once the hub is entered, a combatant NAME joins the company
//!                                     with these kit items, stowed in the arsenal as a hire stows a kit (a debug
//!                                     stand-in for a loaded career's employee); its weapons and shields are held,
//!                                     the rest worn, in its outfit and its six loadouts (given again, more join)
//!          --hub-enter slot,...       play arenahub: once the manager stands, the board's match begins with this
//!                                     lineup of company pool slots (0 the manager, 1 the first employee); without
//!                                     0 the match is spectated (debug)
//!          --hub-arsenal id,id,...    play arenahub: once the hub is entered, stow these items in the arsenal with no
//!                                     flags (a debug stock for the loadout form's kit)
//!          --hub-stash id,id,...      play arenahub: once the hub is entered, put these ids into the hub stash (debug tool)
//!          --trace <file.csv>         the player's body (else every simulated body) after every 83 Hz tick, in cm
//!          --trace-all                with --trace: every simulated character body, the player's among them
//!          --debug-bodies             start with the body overlay and joint readout shown (F3 toggles it)
//!          --debug-nav                draw the level's navigation grid around the view (F6 toggles it)
//!          --flame-sword              debug: the player holds "Sword GSF 01" with a Power Crystal C in its first
//!                                     socket, so its blade lights (the item ability's flame row); `--ability-item 3`
//!          --ability-item N[,cold][,npc|,npc-only]  debug: the player holds the type-N ability item (1 the
//!                                     lightning mace with a Power Crystal A, 2 the self-sharpening sword with a
//!                                     B, 3 the flame sword with a C) in its first socket; `cold` leaves the socket
//!                                     empty, `npc` also hands it to every other character holding its model,
//!                                     `npc-only` only to them
//!          --no-torch                 play mode: the player starts without the carried torch (a new story then
//!                                     lays the start's torch beside the player, as the original's start does)
//!          --floor-torch x,y,z[,rx,ry,rz]  a lit torch lying on the floor here (metres; optionally its frame as X, Y, Z degrees), as the story start has it
//!          --debug-lights M           log the point lights within M metres of the player (level view: the camera), once
//!          --nav-refresh-moved        debug: a door or prop that comes to rest somewhere new refreshes the navigation grid
//!                                     under it (the original refreshes only where a lifted item is let go)
//!          --static-doors             debug: hinged doors stay static level geometry, as before they became bodies
//!          --static-mechanisms        debug: levers and push surfaces stay static level geometry, as before they became bodies
//!          --static-sliding-doors     debug: sliding doors (portcullises) stay static level geometry, as before they became bodies
//!          --debug-gui-form           open one empty GUI form through the draw skin's path
//!          --versus                   debug: set the versus lobby's flag (never set in Exanima 0.9.5), so the
//!                                     arena page shows VERSUS; its creator's READY finds no lobby form
//!          --open-settings <page>     once loaded, open the menu and the Settings form on its settings or controls page
//!          --open-creator <mode>      once loaded, open the character creator: story (the background picker),
//!                                     story-all (the picker with every background unlocked), story:N
//!                                     (background N), begin:N (background N's creator commits its opening
//!                                     record at once: a new story starts unattended), powers (the
//!                                     unknown background's creator, named if unnamed, presses its final
//!                                     button on both pages so the power tree's creation prompt opens),
//!                                     practice, expert, arena, recruit or versus
//!          --open-container FRAME     open the container nearest the player in its popup that many frames after the load
//!          --open-loot FRAME          debug: open the loot window of the dead body nearest the player that many frames
//!                                     after the load
//!          --debug-path x,y,z         play mode: plan a path from the player's feet to this point (metres) and draw it,
//!                                     again whenever the player has moved a metre or the grid has changed
//!          --searcher <id>            play mode: the level character with this record id (hex with 0x) gets the
//!                                     role edits of Derrin's recruitment and the Explorer role: it follows the
//!                                     player and searches the dead bodies, containers and loose items near it
//!                                     (Derrin, the story companion, is 0x2b in a new story's exanima01)
//!          --searcher-shots <dir>     play mode: save a screenshot into <dir> whenever a follower's search picks,
//!                                     settles or takes something, and once its re-dress has had time to show
//!          --debug-column x,z[/x,z…]  once loaded, log every mesh over each floor point: name, heights, shadow level, how it casts
//!          --profiler                 frame profiler: main/render thread and GPU times, overlay shown (F10 toggles)
//!          --perf-log <seconds>       frame profiler on, its report logged every so often
//!          --schedule-ambiguities     log the fixed step's (and the brains' chain's) pairs of unordered systems that
//!                                     touch the same data
//!          --sim-inline               run the simulation's own world on the frame's thread instead of its thread
//!          --sim-lockstep             step the simulation in lockstep with the frame's fixed loop (default: free of the
//!                                     frame on its own 12 ms clock, as the original's thread; `--fixed-frames`,
//!                                     `--sim-inline` and `--no-sim-bridge` step in lockstep too)
//!          --sim-digest <file>        write a hash of every bridged type after each fixed step (one world vs bridge)
//!          --hold-loading             (kept for old scripts: game time always holds behind the loading screen)
//!          --spectate                 enter the controls' spectate session after the load (double click a character to follow it)
//!          --no-sim-bridge            keep the fixed step in the frame's world (default: the simulation's world, behind the copy bridge)
//!          --sim-boundary <file>      200 body ticks after the load, write which data the fixed step shares with the frame's
//!                                     schedules, by direction (the simulation thread's hand-off)
//! keys:    F9                         level and play views: the map panel (view switches, switch to another level)
//!          --draw-trace <file.csv>    the player's drawn pelvis, the camera and the render fraction each frame
//!          --frame-digest <file.csv>  debug: hashes of each frame's picture inputs past the loading screen (cameras,
//!                                     lights, drawn meshes, materials, images, GI), to find where two runs part
//!          --joint-trace <file.csv>   every joint of every simulated body after every 83 Hz tick (degrees, cm)
//!          --pair-trace <file.csv>    every contact between two body parts found in each 83 Hz tick (cm)
//!          --fixed-frames             every frame advances game time by exactly 1/60 s, so runs repeat tick for tick
//!                                     (the arena's draws read a fixed counter instead of the clock;
//!                                     the characters are dressed in one frame, in spawn order)
//!          --sim-speed <f>            run the simulation at this speed (e.g. 0.25)
//!          --pause-at-tick <n>        pause the simulation at the end of body tick n
//!          --pause-on-stretch <cm>    pause the simulation when a link goes this far past its slack
//!          --pause-after-jet <n>      pause the simulation n body ticks after the first blood jet
//!          --pause-on-hit <n>         pause the simulation n ticks after the player's first blow lands
//!          --pause-after-collapse <n> pause the simulation n ticks after the first killing blow starts a collapse
//!          --press key@frame,...      press keys (Ctrl, Shift, Esc, Enter, the arrows, Home, End, Backspace and Delete among them) or mouse buttons (LMB, RMB, MMB) at frames after
//!                                     loading (e.g. `.@400,F8@500,LMB@600`); `key@a-b` holds it from frame a to b
//!          --cursor x,y               play mode: the cursor stays at this window point (logical pixels), for unattended runs
//!          --click frame,...          click the left mouse button at frames after loading
//!          --click-at x,y@frame;...   move the scripted pointer to the window point (logical pixels) and click the
//!                                     left mouse button there at frames after loading
//!          --wheel delta@frame,...   debug: turn the mouse wheel by delta (120 a notch, up positive) at frames
//!                                     after loading
//!          --debug-hint TEXT          debug: the inventory's Primary button carries this tooltip text
//!          --drag-at x,y>x,y@frame[-end];...
//!                                     debug: press the left mouse button at the first window point (logical
//!                                     pixels) at the frame, move the scripted pointer to the second by the end
//!                                     frame (30 frames later by default) and let go on the frame after (an
//!                                     item panel's drag)
//!          --toggle-door FRAME        debug: toggle the bound hinged door nearest the player (a shut one is driven
//!                                     open) that many frames after the level's rooms exist, or at the first frame
//!                                     after that its body is bound; logs its angle
//!          --object-click F[d][l][#id],...  debug: click the placed container nearest the player at frames
//!                                     after loading (d: the double click, l: as a hit on level geometry, #id: the
//!                                     placed object with this hexadecimal id instead, e.g. 200#587)
//!          --game-event CODE@FRAME,... debug: raise the story scripts' GameEvent CODE at frames after loading
//!                                     (memory fragment 0xc00001, raise dead 0xda0115, awakenings 0xc10ec1-3)
//!          --encounter-script TEXT    debug: run TEXT as one more encounter script of every encounter (after the
//!                                     roles' own, observer as Actor[0], partner as Actor[1]), e.g.
//!                                     "StartDialogue(Greeting);"
//!          --use-item ID@FRAME        debug: put the item into the pack and call its use hook at that frame
//!          --double-click ID@FRAME    debug: put the item into the pack and run its entry's double click at that
//!                                     frame (a kind-5 deck opens the divination reading)
//!          --kit-use clean|repair:ID@FRAME,... debug: release a brush or repair sphere on the pack entry ID at that frame
//!                                     after loading, as its double click in the pack would (the use cursor)
//!          --item-card ID@FRAME       debug: open the item's description card at the pointer (`--cursor`) at that frame
//!                                     after loading, as a world object's click would
//!          --gui-drop ID@FRAME[,..]   debug: put each item into the pack and drop it into the world at its frame
//!                                     after loading, as a drag out of the window would (hold LMB to lift it)
//!          --character-use ID@FRAME[+],...  debug: the player's interaction (Ctrl/double click) on the living
//!                                     character with that record id at that frame after loading (`+`: with
//!                                     a Loyalty marker the player cast on it first)
//!          --doll-drop ID:FLAGS@FRAME[+],...  debug: put each item with its flags into the pack and drop it onto
//!                                     the inventory's character view at its frame after loading (`+`: on the
//!                                     view's right half with Insight's technique 8 known, so a weapon goes
//!                                     into the off hand)
//!          --pad-press name@frame,... debug: a scripted gamepad in controller mode (talk, select, up, down, powers,
//!                                     use-power, combat, pause, inventory, skills, swap, power-tree, attack (the emulated left button);
//!                                     the menu set: menu-select, menu-back, menu-exit, menu-up/down/left/right,
//!                                     scroll-up/down/left/right;
//!                                     `name@from-to` holds it), frames after the load
//!          --figure-drag FROM>TO@FRAME debug: press on the inventory figure at FROM at that frame after loading
//!                                     and release at TO two frames later (a drag off the figure); a point is
//!                                     vX,Y (fractions of the view), pX,Y (of the pack panel) or X,Y (pixels)
//!          --figure-card AT@FRAME     debug: the figure's card action (its right press) at AT
//!          --save-dir <dir>           the folder the game saves into (a new slot only; a slot file that holds bytes is
//!                                     never written over) and loads `--arena-slot` from; its Exanima.set gives a
//!                                     story player who skipped the creator the unknown background's saved preset
//!          --save-at frame,...        with --save-dir: save the session to a new slot at frames after the load (the
//!                                     story at the loaded level, or the arena company when the hub is loaded)
//!          --arena-slot <n>           with --save-dir: the arena hub, once entered, loads ArenaNNN.rsg as the original's
//!                                     full load does (tables, shelf regeneration, world clock, player record reset)
//!          --open-saves story|arena   with --save-dir: once loaded, open the saves' character screen (the menu's
//!                                     CONTINUE): the slot list, the character, delete, CONTINUE
//!          --portal-reset yes|no      with --open-saves: answer the "Reset to portal" box (a pre-0.9.5 story save
//!                                     past the portal raises it) 120 frames after it comes up
//!          --load-slot n[:save|:checkpoint]  with --save-dir: once loaded, open the story saves' screen and CONTINUE
//!                                     ExanimaNNN from it (the save first by default, as the screen's kind 1)
//!          --saves-press name,...      with --open-saves (debug): press the screen's buttons in turn, one every 120
//!                                     frames (previous, next, delete, toggle, continue, back; the delete box's
//!                                     confirm and cancel)
//!          --level-change lvl@frame,...  play mode: change level in process at frames after the first load (loading
//!                                     frames do not count), logging entity, physics-body and asset counts per level;
//!                                     reset:lvl changes behind a world reset (session start, save load, arena round)
//!          --debug-wound b,r[,dx,dy,dz]  a test wound on the player's (or the character view's) body part b
//!                                     (1–18 or chest, luarm, …), radius r cm, smeared along d cm; repeatable
//!          --weapon-blood <a>         the player's (or the character view's) weapon holds blood a (0–1) from the start
//!          --debug-spray b,R[,dx,dy,dz]  a blood jet from the player's (or the character view's) body part b every
//!                                     second, as a bleeding blow of size R swinging along d would spray; repeatable
//!          --debug-arcs               play mode: the Shock power's arcs on the player's right hand
//!          --debug-barricade          play mode: a force barricade raised 2 m in front of the player
//!          --debug-wisps              play mode: the constant displacement's wisps on the player's body
//!          --powers <id,id,...>       play mode: the powers the player knows (hex or decimal), for the power bar
//!          --debug-cast slot@f[~r]    play mode: at frame f after the load the player casts the power in bar slot
//!                                     slot (0-based, the order of --powers) and at frame r uses it again (the release);
//!                                     the cursor's ground point goes 1.5 m beyond the player; repeatable
//!          --debug-scan <frame>       play mode: at that frame after the load the player gets a reconstruction
//!                                     device's scan (it opens 1600 ms later), as a use that passed the checks starts it,
//!                                     with the story's reconstruction word set (a scripted story death is reconstructed)
//!          --debug-slot <frame>       play mode: at that frame after the load a stand-in Power Crystal A goes on every
//!                                     teleporter's slot and a Power Crystal L on every reconstruction device's slot
//!          --debug-portal-use <frame> play mode: at that frame after the load the player runs the portal use (the
//!                                     dissolve burst over its body and portaluse01), with no level change
//!          --debug-exit <frame>       play mode: at that frame after the load the player crosses the level's first
//!                                     exit zone with the portal bit (else its first exit zone): the level change
//!          --debug-bubble f[,hold]    play mode: at frame f after the load a teleport bubble is made around the player;
//!                                     with hold it charges, swells and is freed after 7 s, else it rests and shrinks
//!          --debug-force-cast <s>     play mode: every s seconds the player casts its first power at the nearest character, logging GI shapes and struck bodies' pin gain
//!          --health yellow,red        play mode: the player's starting health (a human's full health is 0.25)
//!          --hurt-casters <r>         play mode: every other character that knows a power has its yellow and red
//!                                     health set to r of its most once loaded (a debug tool: the AI's summoning
//!                                     waits for its caster at three quarters or less)
//!          --give id,id,...           play mode: the player starts with these items in its pack (e.g. `474`, the
//!                                     exanima06 gate's key token)
//!          --fell-player <frame>      play mode: the player collapses at this frame after the load, as a blow that
//!                                     empties its yellow health starts it (its red health is kept; a debug tool)
//!          --fell-nearest <frame>     play mode: the living character body nearest the player collapses at this
//!                                     frame after the load as --fell-player's does, then dies (a debug tool)
//!          --sync-content             debug: no content stream thread; the item icons' models and a loaded save's
//!                                     player body are built on the main thread where they are needed (timings)
//!          --story-session            play mode: the level runs as a story-mode session (the story hook's knock-out,
//!                                     revive with its alarm return, and death), not a practice session without one
//!          --new-game story[:N]       play mode: once loaded, a new story (background N, default 0) starts through the
//!                                     flow's session begin, as the creator's BEGIN starts one: its new slot (with
//!                                     --save-dir, in that folder), exanima01's load and the story's saves; the play
//!                                     level's player stands in for the created character. The arena career's start
//!                                     is the creator's commit, so only the story is offered
//!          --env-seed <n>             the outdoor levels' sun and weather draw from seed n (nonzero) instead of the
//!                                     clock, so two runs of an outdoor level give the same picture (EXA_SCENE_SEED
//!                                     does the same)
//!          --perks a,b,...            play mode: the player's perks (e.g. `remise,feint`: hold to chain the other
//!                                     side's attack, renew a released swing)
//!          --heartbeat                play mode: the low-health heartbeat in any level (the original: story mode only)
//!          --undying                  play mode: the player's health is refilled after every frame and body tick, so long
//!                                     scripted fights run on (a single blow from full health can still kill)
//!          --feral <f>                play mode: the player's record has feral level f (0–1): its blows' red damage
//!                                     goes to yellow, and it spawns with a feral character's stats
//!          --opponent-feral <f>       the debug duellist (`--opponent`) spawns with a feral character's stats of level f
//! ```
//!
//! The user's settings files (`docs/formats/SETTINGS.md`) are read from
//! `EXARUST_USER_DIR`, else the platform's configuration folder and
//! `exarust`: the window size, full screen, vertical sync, supersampling,
//! the frame-rate readout and the GUI size they name apply unless the
//! command line says otherwise, and the store's key bindings are used.
//! The first run (the file's `FirstRun` still set) runs the GPU benchmark
//! and stores the levels it detects, as the original's first start does
//! (not in a grid quadrant or a `--screenshot` run).
//!
//! In tile-grid levels only the rooms the player can see are drawn, as in
//! the original: the player's room and those behind a door within 2 m; the
//! rooms behind their doors are covered by black lids and the rest is black.
//! In `level` mode with `--camera` the rooms follow the point 20 m in front
//! of the camera (the original camera's target); `level` without
//! `--camera` (the overview) and `--all-rooms` show every room.
//!
//! Controls: hold the right mouse button to look, WASD to move, Q/E down/up,
//! Shift to go faster. Debug keys (`docs/DEBUGGING.md`): F3 body overlay, F4
//! only the inspected body, F5 inspect the body under the cursor, F6 the
//! navigation grid, F7 start every keyframe track of the level, P pause,
//! `.` step one tick, `[` / `]` slower / faster.

#[cfg(test)]
mod app_skips_test;
mod column;
mod draw_trace;
mod frame_digest;
mod frame_loop;
mod grid;
#[cfg(test)]
mod headless_trace_test;
mod human;
mod human_sheet;
mod map_panel;
mod message_box;
mod offscreen;
mod profiler;
#[cfg(test)]
mod schedule_ambiguity_test;
mod sim_boundary;
mod user_settings;
mod viewer;

use std::ops::Range;
use std::path::PathBuf;
use std::sync::Arc;

use bevy::prelude::*;
use exa_assets::{Game, GameData, locate_install};

#[derive(Resource, Clone, Debug)]
pub enum View {
    Level(String),
    Model { pack: String, entry: String },
    Texture(String),
    Character { motion: String },
    Play(String),
}

#[derive(Resource, Clone, Debug, Default)]
pub struct Options {
    pub camera: Option<[f32; 5]>,
    /// Vertical field of view, degrees.
    pub fov: Option<f32>,
    /// Lights cast no shadows.
    pub no_shadows: bool,
    /// Debug: rooms' lids stay out of the lights' cube faces.
    pub no_cube_lids: bool,
    /// Debug: the scene's visible pass leaves the main view's list alone.
    pub no_sector_cull: bool,
    /// Debug: the scene's node passes skip the alias link tests.
    pub no_alias_links: bool,
    /// Debug: no portal scissor on the decal and blended surfaces.
    pub no_sector_scissor: bool,
    /// Debug: decal and blended surfaces draw without the original's
    /// projection depth bias.
    pub no_list_depth_bias: bool,
    /// Debug: one state in one sector keeps Bevy's distance order.
    pub no_registration_order: bool,
    /// Debug: lights reach meshes in rooms they have no alias in.
    pub no_room_lights: bool,
    /// The sun keeps Bevy's cascades in terrain levels too.
    pub bevy_sun_cascades: bool,
    /// The voxel GI settings.
    pub gi: exa_world::gi_volume::GiSettings,
    /// Draw at window resolution instead of 4× supersampling.
    pub no_supersample: bool,
    /// Hide the frame-rate readout.
    pub no_fps: bool,
    /// Show the original's start-up splash (the BME logos) over the start,
    /// then the main menu.
    pub splash: bool,
    /// Run the GPU benchmark after the start and take its quality levels.
    pub benchmark: bool,
    /// Present frames as soon as they are drawn (for measuring).
    pub no_vsync: bool,
    /// The original's frame-rate cap: positive is a fixed rate, negative
    /// automatic (the display's rate), zero off. `None` (off) unless the
    /// command line or the settings file's `FPSLimit` gives one.
    pub max_fps: Option<i32>,
    /// Window size in logical pixels.
    pub size: Option<(u32, u32)>,
    /// Window position on the desktop, for tiling parallel test runs
    /// (`--window-at X,Y`, or `EXA_WINDOW_AT`). Wayland ignores client
    /// positions; run under X11 (`WAYLAND_DISPLAY` unset) to place it.
    pub window_at: Option<(i32, i32)>,
    /// Full screen over the primary display (borderless; the settings'
    /// `ScreenWidth`/`ScreenHeight` can ask for another display mode).
    pub fullscreen: bool,
    /// Ignore the user's settings files.
    pub no_settings: bool,
    /// Play mode: start here instead of the level's start (metres).
    pub at: Option<[f32; 3]>,
    /// A torch fire at this point (metres).
    pub torch: Option<[f32; 3]>,
    /// Play mode: dead humans lying at these points (metres).
    pub corpses: Vec<[f32; 3]>,
    /// `--spawn-race n@x,y,z`: living characters of race byte n placed
    /// at these points (a debug tool).
    pub spawn_races: Vec<(u8, [f32; 3])>,
    /// `--fire x,y,z[,size]`: play mode fires standing at these points.
    pub fires: Vec<([f32; 3], f32)>,
    pub screenshot: Option<PathBuf>,
    pub frames: u32,
    /// `--frames` was given: without a screenshot the run ends after them.
    pub frames_given: bool,
    /// Camera exposure; dungeon interiors need far less than daylight.
    pub ev100: f32,
    /// Show every room of a tile-grid level, as if all were active.
    pub all_rooms: bool,
    /// Hold "forward" in play mode (for unattended checks).
    pub autowalk: bool,
    /// Character view: let the body go limp and fall.
    pub limp: bool,
    /// Model view: smooth every mesh once, as the original's `msm` debug
    /// command smooths a scene.
    pub msm: bool,
    /// Character view: the body of this race (character race byte).
    pub race: Option<u8>,
    /// Character view and the player: the physique the body (and its
    /// apparel) is morphed by; none leaves it as its model stores it.
    pub physique: Option<exa_formats::morph::Physique>,
    pub(crate) appearance: human::Appearance,
    /// Deal every simulated character body a blow at this frame.
    pub shove: Option<u32>,
    /// Deal every prop body near the player a blow at this frame.
    pub shove_props: Option<u32>,
    /// Pull the nearest door and turn the nearest lever at this frame.
    pub mechanism_poke: Vec<u32>,
    /// Hand the player's running Kinesis the nearest prop at this frame.
    pub kinesis_pick: Option<u32>,
    /// Apparel for the character (`Characters.rpk` entries).
    pub outfit: Vec<String>,
    /// Weapon in the right hand (`Objects.rpk` entry).
    pub weapon: Option<String>,
    /// `--weapon-seeds a,b[,q]`: the factory weapon's seeds and quality.
    pub weapon_seeds: Option<([u32; 2], u8)>,
    /// Spawn an armed opponent in play mode.
    pub opponent: bool,
    /// The opponent stands its ground (no steps, no strikes).
    pub still_opponent: bool,
    /// The debug duellist takes a level character's brain too.
    pub opponent_brain: bool,
    /// `--opponent-powers`: the powers the debug duellist knows, cast by
    /// its combat state through the AI front ends.
    pub opponent_powers: Vec<u32>,
    /// `--opponent-turn`: degrees the debug duellist starts turned from
    /// facing the player.
    pub opponent_turn: f32,
    /// `--opponent-race`: the race byte the debug duellist's brain is made
    /// from (its body stays human), so it installs that race's sense.
    pub opponent_race: Option<u8>,
    /// A shield on the duellist's off arm (an object model, or `any`).
    pub opponent_shield: Option<String>,
    /// A shield on the player's off arm (an object model, or `any`).
    pub shield: Option<String>,
    /// Fixed ticks each spawn's pelvis height is logged for (default 120).
    pub spawn_watch: Option<u32>,
    /// Play mode: the player spawns with the flat-floor bit (the original's
    /// lying spawn's state word).
    pub flat_floor: bool,
    /// Lay an arena match out as the original's template of this id does.
    pub arena_match: Option<i32>,
    /// The arena match's rank, for the generated opponents' level.
    pub arena_level: i32,
    /// The arena match's gear tier.
    pub arena_tier: i32,
    /// The drawn weapon variants, per opponent in spawn order. Zero is none.
    pub arena_weapons: Vec<u32>,
    /// Write the body state after every tick here (CSV).
    pub trace: Option<PathBuf>,
    /// Trace every simulated character body, the player's among them.
    pub trace_all: bool,
    /// Start with the body overlay shown.
    pub debug_bodies: bool,
    pub skeleton: bool,
    pub(crate) human_sheet: Option<human_sheet::Sheet>,
    /// Start with the navigation grid drawn.
    pub debug_nav: bool,
    /// Play mode: the player carries no torch (Exarust's debug option).
    pub no_torch: bool,
    /// Debug (`--ability-item`, `--flame-sword`): the player holds an
    /// ability item, with its crystal socketed unless cold.
    pub ability_item: Option<exa_game::item_ability::DebugAbilityItem>,
    /// A lit torch lying on the floor here (metres; Exarust's debug option).
    pub floor_torch: Option<Vec<f32>>,
    /// Log the point lights within this many metres of the player.
    pub debug_lights: Option<f32>,
    /// Refresh the navigation grid under moving meshes that come to rest
    /// (Exarust's debug option).
    pub nav_refresh_moved: bool,
    /// Keep hinged doors static level geometry instead of bodies under the
    /// hand (Exarust's debug option).
    pub static_doors: bool,
    /// Debug: toggle the bound door nearest the player this many frames
    /// after the level's rooms exist (`--toggle-door`).
    pub toggle_door: Option<u32>,
    /// Keep levers and push surfaces static level geometry (Exarust's
    /// debug option).
    pub static_mechanisms: bool,
    /// Keep sliding doors static level geometry instead of bodies
    /// (Exarust's debug option).
    pub static_sliding_doors: bool,
    /// Open one empty form through the GUI draw path.
    pub debug_gui_form: bool,
    /// Debug: set the versus lobby's flag, which Exanima 0.9.5 never sets,
    /// so the arena page shows VERSUS.
    pub versus: bool,
    /// Open the menu and the Settings form on this page (0 Settings, 1
    /// Controls) once loaded.
    pub open_settings: Option<u8>,
    /// Open the character creator in this mode once loaded
    /// (`--open-creator`).
    pub open_creator: Option<String>,
    /// Play mode: open the placed container nearest the player in its
    /// popup this many frames after the load (`--open-container`).
    pub open_container: Option<u32>,
    /// Play mode: open the loot window of the dead body nearest the player
    /// this many frames after the load (`--open-loot`).
    pub open_loot: Option<u32>,
    /// Play mode: the debug path's goal (`--debug-path`, metres).
    pub debug_path: Option<[f32; 3]>,
    /// Play mode: the level character with this record id is recruited as
    /// an Explorer and follows the player, searching the dead, containers
    /// and loose items (`--searcher`).
    pub searcher: Option<u32>,
    /// Play mode: save screenshots of the search's steps into this folder
    /// (`--searcher-shots`).
    pub searcher_shots: Option<std::path::PathBuf>,
    /// Once loaded, log every mesh over these floor points (x, z in metres).
    pub debug_column: Vec<[f32; 2]>,
    /// Log the frame profiler's report every this many seconds.
    pub perf_log: Option<f32>,
    /// Turn the frame profiler on with its overlay shown (F10 toggles it).
    pub profiler: bool,
    /// Log the fixed step's ambiguous system pairs when it is built.
    pub schedule_ambiguities: bool,
    /// Run the simulation's world on the frame's thread (`--sim-inline`).
    pub sim_inline: bool,
    /// Step the simulation in lockstep with the frame's fixed loop
    /// (`--sim-lockstep`; free of the frame by default).
    pub sim_lockstep: bool,
    /// Keep the fixed step's schedules in the frame's world instead of
    /// running them in the simulation's behind the lockstep copy bridge
    /// (`--no-sim-bridge`).
    pub no_sim_bridge: bool,
    /// Write the fixed step's shared data here (`--sim-boundary`).
    pub sim_boundary: Option<PathBuf>,
    /// Write a digest of every bridged type after each fixed step
    /// (`--sim-digest`).
    pub sim_digest: Option<PathBuf>,
    /// Hold game time while the loading screen shows (`--hold-loading`).
    pub hold_loading: bool,
    /// Enter the controls' spectate session once the load is over
    /// (`--spectate`).
    pub spectate: bool,
    /// Write every joint after every tick here (CSV).
    pub joint_trace: Option<PathBuf>,
    /// Write where the frame drew the player each frame (`--draw-trace`).
    pub draw_trace: Option<PathBuf>,
    /// Write hashes of each frame's picture inputs (`--frame-digest`).
    pub frame_digest: Option<PathBuf>,
    /// Write every contact between body parts after every tick here (CSV).
    pub pair_trace: Option<PathBuf>,
    /// Every frame advances game time by exactly 1/60 s, so that runs
    /// repeat tick for tick.
    pub fixed_frames: bool,
    /// The simulation's speed, its scripted pauses (tick; cm past a slack).
    pub sim_speed: Option<f32>,
    pub pause_at_tick: Option<u64>,
    pub pause_on_stretch: Option<f32>,
    /// Pause the simulation this many ticks after the first blood jet.
    pub pause_after_jet: Option<u64>,
    /// Pause the simulation this many ticks after the player's first blow
    /// lands.
    pub pause_on_hit: Option<u64>,
    /// Pause the simulation this many ticks after the first body starts
    /// its collapse.
    pub pause_after_collapse: Option<u64>,
    /// Keys and buttons pressed at frames after the load (for unattended
    /// checks): each is held over its frames and let go at the range's end.
    pub press: Vec<(Press, Range<u32>)>,
    /// Play mode: a cursor fixed at this window point (logical pixels).
    pub cursor: Option<[f32; 2]>,
    /// Left mouse button clicks at frames after the load.
    pub clicks: Vec<u32>,
    /// `--object-click`: scripted clicks on the nearest placed container.
    pub object_clicks: Vec<exa_game::object_click::ScriptedObjectClick>,
    /// `--kit-use clean|repair:ID@FRAME,...`: kits released on pack entries.
    pub kit_use: exa_game::use_cursor::KitScript,
    /// `--use-item ID@FRAME`: the item's use hook, as its double click.
    pub use_item: exa_game::use_cursor::UseScript,
    /// `--double-click ID@FRAME`: the item's pack entry double clicked.
    pub double_click: exa_game::use_cursor::DoubleClickScript,
    /// `--game-event CODE@FRAME,...`: script `GameEvent` codes raised at
    /// frames after the load.
    pub game_events: Option<exa_game::game_event_live::GameEventScript>,
    /// `--encounter-script TEXT`: run as one more encounter script.
    pub encounter_script: Vec<u8>,
    /// `--gui-drop ID@FRAME[,ID@FRAME...]`: the items dropped out of the pack.
    pub gui_drop: exa_game::gui_drop::GuiDropScript,
    /// `--item-card ID@FRAME`: the item's card opened at the pointer.
    pub item_card: exa_game::item_card::CardScript,
    /// `--figure-drag FROM>TO@FRAME` and `--figure-card AT@FRAME`: a drag
    /// off the inventory figure and its card action.
    pub figure: exa_game::figure_pick::FigureScript,
    /// `--doll-drop ID:FLAGS@FRAME`: the item dropped onto the doll.
    pub doll_drop: exa_game::doll_view::DollDropScript,
    /// `--character-use ID@FRAME[+]`: the player's interaction on a living
    /// character.
    pub character_use: exa_game::character_use::CharacterUseScript,
    /// Play mode: in-process level changes at frames after the first load
    /// (`level@frame`), each logged with an entity, physics and asset count.
    pub level_changes: Vec<(String, u32)>,
    /// `--save-dir`: the folder the running game saves into and loads
    /// arena slots from.
    pub save_dir: Option<std::path::PathBuf>,
    /// `--pad-press`: the scripted gamepad's actions.
    pub pad_press: Option<exa_game::gamepad::ScriptedPad>,
    /// `--save-at`: frames after the load at which a save to a new slot is
    /// asked for.
    pub save_at: Vec<u32>,
    /// `--arena-slot`: the arena slot the hub loads once entered.
    pub arena_slot: Option<u32>,
    /// `--open-saves`: the game mode the saves' screen opens for once
    /// loaded (4 the story, 8 the arena).
    pub open_saves: Option<i32>,
    /// `--portal-reset yes|no`: answer the saves' screen's "Reset to
    /// portal" box (`exa_game::save_screen::ScriptedSaveScreen`).
    pub portal_reset: Option<bool>,
    /// `--saves-press`: the saves' screen's buttons pressed in turn (debug).
    pub saves_press: Vec<exa_game::save_screen::Target>,
    /// `--load-slot`: the story slot continued from the saves' screen, and
    /// whether its checkpoint is read first.
    pub load_slot: Option<(u32, bool)>,
    /// Test wounds on the player's or the character view's body.
    pub debug_wounds: Vec<exa_character::blood::DebugWound>,
    /// Test blood jets from the player's or the character view's body.
    pub debug_sprays: Vec<exa_character::spray::DebugSpray>,
    /// Blood the player's or the character view's weapon starts with.
    pub weapon_blood: Option<exa_character::blood::DebugWeaponBlood>,
    /// Test thaumaturgy effects on the player.
    pub thaum_debug: exa_game::thaum::live::ThaumDebug,
    /// Scripted casts of the player's bar slots (`--debug-cast`).
    pub debug_casts: Vec<exa_game::thaum::debug_cast::DebugCast>,
    /// The frame a debug scan goes on the player (`--debug-scan`).
    pub debug_scan: Option<u32>,
    /// The frame stand-in crystals go on the devices' slots
    /// (`--debug-slot`).
    pub debug_slot: Option<u32>,
    /// `--debug-portal-use FRAME`.
    pub debug_portal_use: Option<u32>,
    /// `--debug-exit FRAME`.
    pub debug_exit: Option<u32>,
    /// A teleport bubble made around the player (`--debug-bubble`).
    pub debug_bubble: Option<exa_game::effects::bubble_draw::DebugBubbleAt>,
    /// The player's starting yellow and red health.
    pub health: Option<[f32; 2]>,
    /// `--hurt-casters`: the share of its most health every other
    /// character that knows a power is set to once loaded.
    pub hurt_casters: Option<f32>,
    /// Items the player starts with in its pack.
    pub give: Vec<u32>,
    /// The play level runs as a story-mode session.
    pub story_session: bool,
    /// `--new-game`: the new game started once loaded.
    pub new_game: Option<exa_game::new_game::NewGame>,
    /// `--env-seed`: the outdoor presets' fixed seed.
    pub env_seed: Option<u32>,
    /// `--sync-content`: no content stream thread.
    pub sync_content: bool,
    /// The player's perks.
    pub perks: exa_formats::characters::Perks,
    /// Let the low-health heartbeat play in any level.
    pub heartbeat: bool,
    /// Refill the player's health after every frame and body tick.
    pub undying: bool,
    /// Play mode: every arena opponent drops dead at this frame after the
    /// load, so the round ends and its end screen opens (a debug tool).
    pub arena_fell: Option<u32>,
    /// `--undead-opponent <frame>`: the debug duellist takes the story's
    /// body rules (it may rise) and collapses at this frame after the load
    /// (a debug tool for the undead rise).
    pub undead_opponent: Option<u32>,
    /// `--fell-player <frame>`: the player collapses at this frame after
    /// the load (a debug tool for the story knock-out and revive).
    pub fell_player: Option<u32>,
    /// `--fell-nearest <frame>`: the living character body nearest the
    /// player collapses at this frame after the load (a debug tool).
    pub fell_nearest: Option<u32>,
    /// `--arena-auto`: the auto-match switch (continue and rematch alone).
    pub arena_auto: bool,
    /// `--open-hub-window <name>`: open a hub window once the hub is
    /// entered (a debug tool for screenshots).
    pub open_hub_window: Option<String>,
    /// `--shop-buy ROW`: the scripted shop's purchase.
    pub shop_buy: Option<usize>,
    /// `--shop-sell ID`: the scripted shop's sale.
    pub shop_sell: Option<u32>,
    /// `--manage-table STEPS`: Manage Company's scripted table steps.
    pub manage_table: Option<exa_game::hub_forms::ManageTableScript>,
    /// `--board-table STEPS`: the board's scripted fighter-table steps.
    pub board_table: Option<exa_game::arena_hub_live::BoardTableScript>,
    /// `--hub-employee-kit NAME:id,...`: a combatant with this kit joins
    /// the company once the hub is entered (a debug tool).
    pub hub_employee_kit: Vec<(String, Vec<u32>)>,
    /// `--hub-emblem NAME`: the company's emblem preset (debug).
    pub hub_emblem: Option<String>,
    /// `--hub-enter slot,...`: the hub begins the board's match with this
    /// lineup.
    pub hub_enter: Vec<usize>,
    /// `--hub-arsenal id,...`: items stowed in the arsenal once the hub is
    /// entered (a debug tool).
    pub hub_arsenal: Vec<u32>,
    /// `--hub-stash id,...`: ids put into the hub stash once the hub is
    /// entered (a debug tool).
    pub hub_stash: Vec<u32>,
    /// `--click-at x,y@frame;...`: the scripted pointer moves there and
    /// the left mouse button clicks, at frames after the load.
    pub clicks_at: Vec<([f32; 2], u32)>,
    /// `--drag-at x,y>x,y@frame;...`: a left drag from the first point to
    /// the second, pressed at the frame (a debug tool).
    pub drags_at: Vec<Drag>,
    /// `--wheel delta@frame,...`: the mouse wheel turns by `delta` (120 a
    /// notch, up positive) at frames after the load (a debug tool).
    pub wheels: Vec<(i32, u32)>,
    /// `--debug-hint TEXT`: the inventory's Primary button carries this
    /// tooltip text (a debug tool).
    pub debug_hint: Option<String>,
    /// Play mode: the player's record's feral level (0..=1).
    pub feral: Option<f32>,
    /// `--opponent-feral <f>`: the debug duellist's feral level.
    pub opponent_feral: Option<f32>,
    /// Play mode: powers the player knows (`--powers`, hex or decimal).
    pub powers: Vec<u32>,
    /// `--offscreen <file>`: a grid quadrant's game: no window, frames
    /// published to this shared-memory file, input read from stdin.
    pub offscreen: Option<PathBuf>,
}

/// What a `--press` entry presses.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Press {
    Key(KeyCode),
    Button(MouseButton),
}

/// The window's title, also the caption of the original's message boxes.
const WINDOW_TITLE: &str = "Exarust";

fn usage() -> AppExit {
    eprintln!(
        "usage: exarust [--game <dir>] [--camera x,y,z,yaw,pitch] [--screenshot out.png] \
         (level <name> | model <pack> <entry> | texture <name>)"
    );
    AppExit::from_code(2)
}

/// The key a `--press` entry names: a letter, a digit, `.`, `[`, `]`,
/// `Tab`, `Esc`, `Enter`, `Ctrl`, `Shift`, `Up`, `Down` or `F1`–`F12`.
fn key_named(name: &str) -> Option<KeyCode> {
    let fkeys = [
        KeyCode::F1,
        KeyCode::F2,
        KeyCode::F3,
        KeyCode::F4,
        KeyCode::F5,
        KeyCode::F6,
        KeyCode::F7,
        KeyCode::F8,
        KeyCode::F9,
        KeyCode::F10,
        KeyCode::F11,
        KeyCode::F12,
    ];
    let digits = [
        KeyCode::Digit0,
        KeyCode::Digit1,
        KeyCode::Digit2,
        KeyCode::Digit3,
        KeyCode::Digit4,
        KeyCode::Digit5,
        KeyCode::Digit6,
        KeyCode::Digit7,
        KeyCode::Digit8,
        KeyCode::Digit9,
    ];
    let letters = [
        KeyCode::KeyA,
        KeyCode::KeyB,
        KeyCode::KeyC,
        KeyCode::KeyD,
        KeyCode::KeyE,
        KeyCode::KeyF,
        KeyCode::KeyG,
        KeyCode::KeyH,
        KeyCode::KeyI,
        KeyCode::KeyJ,
        KeyCode::KeyK,
        KeyCode::KeyL,
        KeyCode::KeyM,
        KeyCode::KeyN,
        KeyCode::KeyO,
        KeyCode::KeyP,
        KeyCode::KeyQ,
        KeyCode::KeyR,
        KeyCode::KeyS,
        KeyCode::KeyT,
        KeyCode::KeyU,
        KeyCode::KeyV,
        KeyCode::KeyW,
        KeyCode::KeyX,
        KeyCode::KeyY,
        KeyCode::KeyZ,
    ];
    match name {
        "." => Some(KeyCode::Period),
        "[" => Some(KeyCode::BracketLeft),
        "]" => Some(KeyCode::BracketRight),
        "Tab" => Some(KeyCode::Tab),
        "Esc" => Some(KeyCode::Escape),
        "Enter" => Some(KeyCode::Enter),
        "Ctrl" => Some(KeyCode::ControlLeft),
        "Shift" => Some(KeyCode::ShiftLeft),
        "Up" => Some(KeyCode::ArrowUp),
        "Down" => Some(KeyCode::ArrowDown),
        "Left" => Some(KeyCode::ArrowLeft),
        "Right" => Some(KeyCode::ArrowRight),
        "Home" => Some(KeyCode::Home),
        "End" => Some(KeyCode::End),
        "Backspace" => Some(KeyCode::Backspace),
        "Delete" => Some(KeyCode::Delete),
        _ => {
            if let Some(n) = name.strip_prefix('F').and_then(|n| n.parse::<usize>().ok()) {
                return n.checked_sub(1).and_then(|i| fkeys.get(i)).copied();
            }
            let mut chars = name.chars();
            match (chars.next(), chars.next()) {
                (Some(c), None) if c.is_ascii_alphabetic() => letters
                    .get((c.to_ascii_uppercase() as u8 - b'A') as usize)
                    .copied(),
                // The digit row (the power bar's slot keys).
                (Some(c), None) if c.is_ascii_digit() => {
                    digits.get((c as u8 - b'0') as usize).copied()
                }
                _ => None,
            }
        }
    }
}

/// The perks a `--perks` list names (case does not matter), none for an
/// empty list; `None` when a name is not a perk.
fn parse_perks(list: &str) -> Option<exa_formats::characters::Perks> {
    use exa_formats::characters::{Perk, Perks};
    let mut perks = Perks::default();
    for name in list.split(',').map(str::trim).filter(|n| !n.is_empty()) {
        let perk = Perk::ALL
            .into_iter()
            .find(|p| p.name().eq_ignore_ascii_case(name))?;
        perks.insert(perk);
    }
    Some(perks)
}

/// The mouse button a `--press` entry names: `LMB`, `RMB` or `MMB`.
fn button_named(name: &str) -> Option<MouseButton> {
    match name {
        "LMB" => Some(MouseButton::Left),
        "RMB" => Some(MouseButton::Right),
        "MMB" => Some(MouseButton::Middle),
        _ => None,
    }
}

/// Reads `key@frame,...`, where a frame may be a range `from-to` the key
/// is held over (let go at `to`); a single frame is let go the frame after.
fn parse_presses(list: &str) -> Option<Vec<(Press, Range<u32>)>> {
    list.split(',')
        .filter(|s| !s.trim().is_empty())
        .map(|entry| {
            let (key, frames) = entry.trim().rsplit_once('@')?;
            let press = button_named(key)
                .map(Press::Button)
                .or_else(|| key_named(key).map(Press::Key))?;
            let (from, to) = match frames.split_once('-') {
                Some((from, to)) => (from.parse().ok()?, to.parse().ok()?),
                None => {
                    let at: u32 = frames.parse().ok()?;
                    (at, at.checked_add(1)?)
                }
            };
            (to > from).then_some((press, from..to))
        })
        .collect()
}

/// Reads the frame-rate cap: a positive rate, `auto` (the display's rate)
/// or `0` (off).
fn parse_max_fps(value: &str) -> Option<i32> {
    if value == "auto" {
        return Some(-1);
    }
    match value.parse::<i32>() {
        Ok(n) if n >= 0 => Some(n),
        _ => None,
    }
}

/// Reads `level@frame,...`.
fn parse_level_changes(list: &str) -> Option<Vec<(String, u32)>> {
    list.split(',')
        .filter(|s| !s.trim().is_empty())
        .map(|entry| {
            let (level, frame) = entry.trim().rsplit_once('@')?;
            (!level.is_empty()).then_some((level.to_string(), frame.parse().ok()?))
        })
        .collect()
}

/// Reads `frame,...`.
/// Reads `--click-at`'s `x,y@frame` entries, separated by `;`.
fn parse_clicks_at(list: &str) -> Option<Vec<([f32; 2], u32)>> {
    list.split(';')
        .filter(|s| !s.trim().is_empty())
        .map(|entry| {
            let (at, frame) = entry.trim().split_once('@')?;
            let (x, y) = at.split_once(',')?;
            Some((
                [x.trim().parse().ok()?, y.trim().parse().ok()?],
                frame.trim().parse().ok()?,
            ))
        })
        .collect()
}

/// Reads `--wheel`'s `delta@frame` entries, separated by `,`.
fn parse_wheels(list: &str) -> Option<Vec<(i32, u32)>> {
    list.split(',')
        .filter(|s| !s.trim().is_empty())
        .map(|entry| {
            let (delta, frame) = entry.trim().split_once('@')?;
            Some((delta.trim().parse().ok()?, frame.trim().parse().ok()?))
        })
        .collect()
}

/// A scripted drag: from, to (window points), the press's frame and the
/// frame the pointer reaches `to` (the button lets go on the next).
pub type Drag = ([f32; 2], [f32; 2], u32, u32);

/// Reads `--drag-at`'s `x,y>x,y@frame` (or `@from-to`) entries, separated
/// by `;`; a single frame moves for 30 frames.
fn parse_drags_at(list: &str) -> Option<Vec<Drag>> {
    let point = |p: &str| -> Option<[f32; 2]> {
        let (x, y) = p.split_once(',')?;
        Some([x.trim().parse().ok()?, y.trim().parse().ok()?])
    };
    list.split(';')
        .filter(|s| !s.trim().is_empty())
        .map(|entry| {
            let (path, frame) = entry.trim().split_once('@')?;
            let (from, to) = path.split_once('>')?;
            let (start, end) = match frame.split_once('-') {
                Some((a, b)) => (a.trim().parse().ok()?, b.trim().parse().ok()?),
                None => {
                    let at: u32 = frame.trim().parse().ok()?;
                    (at, at.checked_add(30)?)
                }
            };
            (end > start).then_some((point(from)?, point(to)?, start, end))
        })
        .collect()
}

/// Reads `--hub-employee-kit`'s `NAME:id,id,...`.
fn parse_employee_kit(value: &str) -> Option<(String, Vec<u32>)> {
    let (name, ids) = value.split_once(':')?;
    let ids: Option<Vec<u32>> = ids
        .split(',')
        .filter(|s| !s.trim().is_empty())
        .map(|id| id.trim().parse().ok())
        .collect();
    let name = name.trim();
    if name.is_empty() {
        return None;
    }
    Some((name.to_string(), ids?))
}

fn parse_clicks(list: &str) -> Option<Vec<u32>> {
    list.split(',')
        .filter(|s| !s.trim().is_empty())
        .map(|f| f.trim().parse().ok())
        .collect()
}

/// Registers the debug commands the original's units install: `cshd` from
/// the shader programs and `msm` from the mesh subdivider.
fn register_debug_commands(
    mut registry: ResMut<exa_game::commands::CommandRegistry>,
    server: Res<AssetServer>,
) {
    let server = server.clone();
    registry.register("cshd", move |_| {
        let count = exa_render::shader_reload::reload(&server);
        info!("cshd: reloading {count} shader programs");
    });
    registry.register("msm", |argument| {
        // The subdivider's own scene walk needs a live level; the model view
        // smooths at load through `--msm`, which runs the same Loop
        // subdivision on every mesh.
        let argument = String::from_utf8_lossy(argument);
        if argument.is_empty() {
            info!("msm: smoothing a whole scene; use the model view's --msm");
        } else {
            info!("msm: smoothing {argument}; use the model view's --msm");
        }
    });
}

/// A seed word: decimal, or hex with `0x`.
fn parse_seed(word: &str) -> Option<u32> {
    let word = word.trim();
    match word.strip_prefix("0x").or_else(|| word.strip_prefix("0X")) {
        Some(hex) => u32::from_str_radix(hex, 16).ok(),
        None => word.parse().ok(),
    }
}

/// The performance counter a `--fixed-frames` run's arena draws read
/// (`exa_game::arena_match::fix_counter`).
const FIXED_COUNTER_READING: u64 = 0x0123_4567_89AB_CDEF;

fn main() -> AppExit {
    // The original's start enters the engine's floating-point mode (flush
    // and read denormals as zero) on the main thread; the task pools and the
    // simulation thread enter it as they start.
    exa_physics::float_mode::enter();
    let all: Vec<String> = std::env::args().skip(1).collect();
    match all.first().map(String::as_str) {
        Some("grid") => return grid::run(&all[1..]),
        Some("grid-swap") => return grid::swap(&all[1..]),
        Some("grid-shot") => return grid::shot(&all[1..]),
        _ => {}
    }
    let (options, view, game_dir) = match parse_command_line(all) {
        Ok(parsed) => parsed,
        Err(exit) => return exit,
    };

    let Some(root) = locate_install(game_dir.as_deref()) else {
        eprintln!(
            "no Exanima installation: pass --game <dir> or set EXANIMA_DIR (see .env.example)"
        );
        return AppExit::from_code(2);
    };
    let data = match GameData::open(&root) {
        Ok(d) => d,
        Err(e) => {
            eprintln!("cannot open {}: {e}", root.display());
            return AppExit::from_code(2);
        }
    };
    let (mut app, user) = match build_app(options, view, Some(data), Shell::Display) {
        Ok(built) => built,
        Err(exit) => return exit,
    };
    let exit = app.run();
    exa_physics::exit_trace::stage("main: the app's run returned");
    if let Some(user) = &user {
        user.save_store_at_exit();
    }
    exa_physics::exit_trace::stage("main: returns");
    exa_physics::exit_trace::report_live_threads();
    exit
}

/// Reads the game's command line (the arguments after the program's name,
/// the grid's own modes left out): the options, the view and `--game`.
fn parse_command_line(all: Vec<String>) -> Result<(Options, View, Option<PathBuf>), AppExit> {
    let mut args = all.into_iter().peekable();
    let mut game_dir: Option<PathBuf> = None;
    let mut options = Options {
        frames: 90,
        ev100: 6.0,
        ..default()
    };
    let mut positional = Vec::new();
    while let Some(a) = args.next() {
        match a.as_str() {
            "--game" => game_dir = args.next().map(PathBuf::from),
            "--screenshot" => options.screenshot = args.next().map(PathBuf::from),
            "--offscreen" => options.offscreen = args.next().map(PathBuf::from),
            "--all-rooms" => options.all_rooms = true,
            "--limp" => options.limp = true,
            "--msm" => options.msm = true,
            "--no-shadows" => options.no_shadows = true,
            "--no-cube-lids" => options.no_cube_lids = true,
            "--no-sector-cull" => options.no_sector_cull = true,
            "--no-alias-links" => options.no_alias_links = true,
            "--no-sector-scissor" => options.no_sector_scissor = true,
            "--no-list-depth-bias" => options.no_list_depth_bias = true,
            "--no-registration-order" => options.no_registration_order = true,
            "--no-room-lights" => options.no_room_lights = true,
            "--bevy-sun-cascades" => options.bevy_sun_cascades = true,
            "--no-gi" => options.gi.enabled = false,
            "--no-supersample" => options.no_supersample = true,
            "--no-fps" => options.no_fps = true,
            "--splash" => options.splash = true,
            "--benchmark" => options.benchmark = true,
            "--no-vsync" => options.no_vsync = true,
            "--max-fps" => {
                let value = args.next().unwrap_or_default();
                match parse_max_fps(&value) {
                    Some(cap) => options.max_fps = Some(cap),
                    None => {
                        eprintln!("--max-fps: cannot read {value:?} (a rate, auto or 0)");
                        return Err(AppExit::from_code(2));
                    }
                }
            }
            "--no-settings" => options.no_settings = true,
            "--gi-warm-up" => {
                if let Some(n) = args.next().and_then(|v| v.parse().ok()) {
                    options.gi.warm_up = n;
                }
            }
            "--window-at" => options.window_at = args.next().as_deref().and_then(parse_window_at),
            "--size" => {
                options.size = args.next().and_then(|v| {
                    let (w, h) = v.split_once('x')?;
                    Some((w.parse().ok()?, h.parse().ok()?))
                })
            }
            "--fov" => options.fov = args.next().and_then(|v| v.parse().ok()),
            "--race" => options.race = args.next().and_then(|v| v.parse().ok()),
            "--face" | "--wardrobe" | "--human-seed" | "--gender" | "--body-fat" | "--muscle"
            | "--height" | "--age" | "--skin-tone" | "--hair" | "--hair-colour" | "--hair-type"
            | "--beard" | "--hair-pigment" | "--hair-physics" | "--hair-stiffness"
            | "--hair-damping" | "--hair-drag" | "--hair-gravity" | "--hair-passes"
            | "--hair-wind" => {
                let value = args.next().unwrap_or_default();
                if let Err(expected) = options.appearance.set(&a, &value) {
                    eprintln!("{a}: expected {expected}, got {value:?}");
                    return Err(AppExit::from_code(2));
                }
            }
            "--physique" => {
                let text = args.next().unwrap_or_default();
                match exa_assets::morph::parse_physique(&text) {
                    Some(p) => options.physique = Some(p),
                    None => {
                        eprintln!(
                            "--physique: cannot read {text:?} (x,y[,height,age,feral,female])"
                        );
                        return Err(AppExit::from_code(2));
                    }
                }
            }
            "--shove" => options.shove = args.next().and_then(|v| v.parse().ok()),
            "--shove-props" => options.shove_props = args.next().and_then(|v| v.parse().ok()),
            "--mechanism-poke" => {
                options.mechanism_poke = args
                    .next()
                    .unwrap_or_default()
                    .split(',')
                    .filter_map(|f| f.trim().parse().ok())
                    .collect();
            }
            "--kinesis-pick" => options.kinesis_pick = args.next().and_then(|v| v.parse().ok()),
            "--autowalk" => options.autowalk = true,
            "--weapon" => options.weapon = args.next().map(|w| w.replace('+', " ")),
            "--weapon-seeds" => {
                let text = args.next().unwrap_or_default();
                let number = |t: &str| match t.trim().strip_prefix("0x") {
                    Some(hex) => u32::from_str_radix(hex, 16).ok(),
                    None => t.trim().parse().ok(),
                };
                let parts: Vec<Option<u32>> = text.split(',').map(number).collect();
                match parts.as_slice() {
                    [Some(a), Some(b)] => options.weapon_seeds = Some(([*a, *b], 200)),
                    [Some(a), Some(b), Some(q)] if *q < 256 => {
                        options.weapon_seeds = Some(([*a, *b], *q as u8));
                    }
                    _ => {
                        eprintln!("--weapon-seeds: cannot read {text:?} (a,b[,quality])");
                        return Err(AppExit::from_code(2));
                    }
                }
            }
            "--opponent" => options.opponent = true,
            "--opponent-shield" => {
                options.opponent = true;
                options.opponent_shield = args.next();
            }
            "--shield" => options.shield = args.next(),
            "--arena-match" => {
                options.opponent = true;
                options.arena_match = args.next().and_then(|v| v.parse().ok());
            }
            "--arena-level" => {
                options.opponent = true;
                options.arena_level = args.next().and_then(|v| v.parse().ok()).unwrap_or(0);
            }
            "--arena-tier" => {
                options.opponent = true;
                options.arena_tier = args.next().and_then(|v| v.parse().ok()).unwrap_or(0);
            }
            "--arena-weapons" => {
                options.opponent = true;
                options.arena_weapons = args
                    .next()
                    .map(|list| {
                        list.split(',')
                            .filter_map(|value| value.parse().ok())
                            .collect()
                    })
                    .unwrap_or_default();
            }
            "--spawn-watch" => options.spawn_watch = args.next().and_then(|v| v.parse().ok()),
            "--flat-floor" => options.flat_floor = true,
            "--still-opponent" => {
                options.opponent = true;
                options.still_opponent = true;
            }
            "--opponent-brain" => {
                options.opponent = true;
                options.opponent_brain = true;
            }
            "--opponent-turn" => {
                options.opponent = true;
                options.opponent_turn = args
                    .next()
                    .and_then(|v| v.parse().ok())
                    .filter(|f: &f32| f.is_finite())
                    .unwrap_or(180.0);
            }
            "--opponent-powers" => {
                let list = args.next().unwrap_or_default();
                match exa_game::thaum::cast::parse_power_list(&list) {
                    Some(powers) => {
                        options.opponent = true;
                        options.opponent_powers = powers;
                    }
                    None => {
                        eprintln!("--opponent-powers: cannot read {list:?} (id,id,...)");
                        return Err(AppExit::from_code(2));
                    }
                }
            }
            "--trace" => options.trace = args.next().map(PathBuf::from),
            "--trace-all" => options.trace_all = true,
            "--debug-bodies" => options.debug_bodies = true,
            "--skeleton" => options.skeleton = true,
            "--human-profile" => {
                let path = args.next().unwrap_or_default();
                let row = std::fs::read_to_string(&path).map_err(|why| {
                    eprintln!("{a}: {path}: {why}");
                    AppExit::from_code(2)
                })?;
                options.appearance.profile = Some(human::profile_row(&row).map_err(|why| {
                    eprintln!("{a}: {path}: {why}");
                    AppExit::from_code(2)
                })?);
            }
            "--human-sheet" | "--portrait-sheet" | "--base-sheet" => {
                let path = args.next().unwrap_or_default();
                let mode = match a.as_str() {
                    "--portrait-sheet" => human_sheet::Mode::Portrait,
                    "--base-sheet" => human_sheet::Mode::Base,
                    _ => human_sheet::Mode::Body,
                };
                options.human_sheet =
                    Some(human_sheet::Sheet::load(&path, mode).map_err(|why| {
                        eprintln!("{a}: {why}");
                        AppExit::from_code(2)
                    })?);
            }
            "--debug-nav" => options.debug_nav = true,
            "--no-torch" => options.no_torch = true,
            "--flame-sword" => {
                options.ability_item = Some(exa_game::item_ability::DebugAbilityItem::new(
                    exa_game::item_ability::BURNING_BLADE,
                    false,
                    false,
                ));
                options.weapon = Some(exa_game::item_ability::FLAME_SWORD_MODEL.into());
            }
            "--ability-item" => {
                let text = args.next().unwrap_or_default();
                let mut words = text.split(',');
                let kind = words.next().and_then(|k| k.trim().parse().ok());
                let rest: Vec<&str> = words.map(str::trim).collect();
                let Some((kind, (_, model, _))) = kind.and_then(|k| {
                    exa_game::item_ability::DebugAbilityItem::item(k).map(|item| (k, item))
                }) else {
                    eprintln!("--ability-item: 1, 2 or 3 [,cold][,npc], not {text:?}");
                    return Err(AppExit::from_code(2));
                };
                let mut item = exa_game::item_ability::DebugAbilityItem::new(
                    kind,
                    rest.contains(&"cold"),
                    rest.contains(&"npc") || rest.contains(&"npc-only"),
                );
                item.player = !rest.contains(&"npc-only");
                options.ability_item = Some(item);
                options.weapon = Some(model.into());
            }
            "--floor-torch" => {
                options.floor_torch = args.next().and_then(|v| {
                    let p: Vec<f32> = v.split(',').filter_map(|x| x.parse().ok()).collect();
                    (p.len() == 3 || p.len() == 6).then_some(p)
                })
            }
            "--debug-lights" => options.debug_lights = args.next().and_then(|v| v.parse().ok()),
            "--nav-refresh-moved" => options.nav_refresh_moved = true,
            "--static-doors" => options.static_doors = true,
            "--toggle-door" => options.toggle_door = args.next().and_then(|v| v.parse().ok()),
            "--static-mechanisms" => options.static_mechanisms = true,
            "--static-sliding-doors" => options.static_sliding_doors = true,
            "--debug-gui-form" => options.debug_gui_form = true,
            "--versus" => options.versus = true,
            "--open-settings" => {
                let page = args.next().unwrap_or_default();
                options.open_settings = match page.as_str() {
                    "settings" => Some(0),
                    "controls" => Some(1),
                    _ => {
                        eprintln!("--open-settings: settings or controls, not {page:?}");
                        return Err(AppExit::from_code(2));
                    }
                };
            }
            "--open-creator" => {
                let word = args.next().unwrap_or_default();
                if exa_game::creator_screen::CreatorEntry::parse(&word).is_none()
                    && exa_game::creator_screen::begin_entry(&word).is_none()
                    && exa_game::creator_screen::powers_entry(&word).is_none()
                {
                    eprintln!(
                        "--open-creator: story, story-all, story:N, begin:N, powers, practice, expert, arena, recruit or versus, not {word:?}"
                    );
                    return Err(AppExit::from_code(2));
                }
                options.open_creator = Some(word);
            }
            "--open-container" => options.open_container = args.next().and_then(|v| v.parse().ok()),
            "--open-loot" => options.open_loot = args.next().and_then(|v| v.parse().ok()),
            "--perf-log" => options.perf_log = args.next().and_then(|v| v.parse().ok()),
            "--profiler" => options.profiler = true,
            "--schedule-ambiguities" => options.schedule_ambiguities = true,
            "--sim-inline" => options.sim_inline = true,
            // The default now; kept so older command lines still run.
            "--sim-free" => options.sim_lockstep = false,
            "--sim-lockstep" => options.sim_lockstep = true,
            // The default now; kept so older command lines still run.
            "--sim-bridge" => options.no_sim_bridge = false,
            "--no-sim-bridge" => options.no_sim_bridge = true,
            "--sim-boundary" => options.sim_boundary = args.next().map(PathBuf::from),
            "--sim-digest" => options.sim_digest = args.next().map(PathBuf::from),
            "--hold-loading" => options.hold_loading = true,
            "--spectate" => options.spectate = true,
            "--debug-column" => {
                options.debug_column = args
                    .next()
                    .unwrap_or_default()
                    .split('/')
                    .filter_map(|point| {
                        let v: Vec<f32> = point
                            .split(',')
                            .filter_map(|x| x.trim().parse().ok())
                            .collect();
                        <[f32; 2]>::try_from(v.as_slice()).ok()
                    })
                    .collect();
            }
            "--joint-trace" => options.joint_trace = args.next().map(PathBuf::from),
            "--draw-trace" => options.draw_trace = args.next().map(PathBuf::from),
            "--frame-digest" => options.frame_digest = args.next().map(PathBuf::from),
            "--pair-trace" => options.pair_trace = args.next().map(PathBuf::from),
            "--fixed-frames" => options.fixed_frames = true,
            "--sim-speed" => {
                options.sim_speed = args
                    .next()
                    .and_then(|v| v.parse().ok())
                    .filter(|s: &f32| *s > 0.0 && s.is_finite())
            }
            "--pause-at-tick" => options.pause_at_tick = args.next().and_then(|v| v.parse().ok()),
            "--pause-after-jet" => {
                options.pause_after_jet = args.next().and_then(|v| v.parse().ok())
            }
            "--pause-on-stretch" => {
                options.pause_on_stretch = args.next().and_then(|v| v.parse().ok())
            }
            "--pause-on-hit" => options.pause_on_hit = args.next().and_then(|v| v.parse().ok()),
            "--pause-after-collapse" => {
                options.pause_after_collapse = args.next().and_then(|v| v.parse().ok())
            }
            "--press" => {
                let list = args.next().unwrap_or_default();
                match parse_presses(&list) {
                    Some(p) => options.press = p,
                    None => {
                        eprintln!("--press: cannot read {list:?} (key@frame,...)");
                        return Err(AppExit::from_code(2));
                    }
                }
            }
            "--cursor" | "--health" => {
                let v: Vec<f32> = args
                    .next()
                    .unwrap_or_default()
                    .split(',')
                    .filter_map(|x| x.trim().parse().ok())
                    .collect();
                let pair = <[f32; 2]>::try_from(v.as_slice()).ok();
                if a == "--cursor" {
                    options.cursor = pair;
                } else {
                    options.health = pair;
                }
            }
            "--give" => {
                let list = args.next().unwrap_or_default();
                let ids: Option<Vec<u32>> =
                    list.split(',').map(|v| v.trim().parse().ok()).collect();
                match ids {
                    Some(ids) => options.give = ids,
                    None => {
                        eprintln!("--give: cannot read {list:?} (id,id,...)");
                        return Err(AppExit::from_code(2));
                    }
                }
            }
            "--story-session" => options.story_session = true,
            "--new-game" => {
                let word = args.next().unwrap_or_default();
                match exa_game::new_game::NewGame::parse(&word) {
                    Some(game) => options.new_game = Some(game),
                    None if word == "arena" => {
                        eprintln!(
                            "--new-game arena: the arena career starts at the character creator's commit, which the flow has no starter for; use --open-creator arena"
                        );
                        return Err(AppExit::from_code(2));
                    }
                    None => {
                        eprintln!("--new-game: story or story:N (N 0 to 3), not {word:?}");
                        return Err(AppExit::from_code(2));
                    }
                }
            }
            "--env-seed" => {
                let word = args.next().unwrap_or_default();
                match parse_seed(&word) {
                    Some(seed) if seed != 0 => options.env_seed = Some(seed),
                    _ => {
                        eprintln!(
                            "--env-seed: a nonzero u32 (decimal or 0x hex), not {word:?} (zero is the original's word for a fresh clock seed)"
                        );
                        return Err(AppExit::from_code(2));
                    }
                }
            }
            "--sync-content" => options.sync_content = true,
            "--heartbeat" => options.heartbeat = true,
            "--undying" => options.undying = true,
            "--arena-fell" => options.arena_fell = args.next().and_then(|v| v.parse().ok()),
            "--opponent-race" => {
                options.opponent = true;
                options.opponent_brain = true;
                options.opponent_race = args.next().and_then(|v| v.parse().ok());
            }
            "--undead-opponent" => {
                options.opponent = true;
                options.undead_opponent = args.next().and_then(|v| v.parse().ok());
            }
            "--fell-player" => options.fell_player = args.next().and_then(|v| v.parse().ok()),
            "--fell-nearest" => {
                options.fell_nearest = args.next().and_then(|v| v.parse().ok());
            }
            "--arena-auto" => options.arena_auto = true,
            "--shop-buy" => {
                let value = args.next().unwrap_or_default();
                match value.trim().parse() {
                    Ok(row) => options.shop_buy = Some(row),
                    Err(_) => {
                        eprintln!("--shop-buy: cannot read {value:?} (a row number)");
                        return Err(AppExit::from_code(2));
                    }
                }
            }
            "--board-table" => {
                let value = args.next().unwrap_or_default();
                match exa_game::arena_hub_live::BoardTableScript::parse(&value) {
                    Some(script) => options.board_table = Some(script),
                    None => {
                        eprintln!(
                            "--board-table: cannot read {value:?} (roster:ROW, lineup:ROW, drag:ROW:TO, back:ROW, tab:N or winner:ROW, comma separated)"
                        );
                        return Err(AppExit::from_code(2));
                    }
                }
            }
            "--manage-table" => {
                let value = args.next().unwrap_or_default();
                match exa_game::hub_forms::ManageTableScript::parse(&value) {
                    Some(script) => options.manage_table = Some(script),
                    None => {
                        eprintln!(
                            "--manage-table: cannot read {value:?} (drag:FROM:TO, roster:ROW or report:LINE, comma separated)"
                        );
                        return Err(AppExit::from_code(2));
                    }
                }
            }
            "--shop-sell" => {
                let value = args.next().unwrap_or_default();
                let value = value.trim();
                let parsed = match value.strip_prefix("0x") {
                    Some(hex) => u32::from_str_radix(hex, 16).ok(),
                    None => value.parse().ok(),
                };
                match parsed {
                    Some(id) => options.shop_sell = Some(id),
                    None => {
                        eprintln!("--shop-sell: cannot read {value:?} (an item id)");
                        return Err(AppExit::from_code(2));
                    }
                }
            }
            "--open-hub-window" => {
                let name = args.next().unwrap_or_default();
                if !exa_game::hub_forms::hub_window_name_ok(&name) {
                    eprintln!(
                        "--open-hub-window: one of {:?}, not {name:?}",
                        exa_game::hub_forms::HUB_WINDOW_NAMES
                    );
                    return Err(AppExit::from_code(2));
                }
                options.open_hub_window = Some(name);
            }
            "--debug-arcs" => options.thaum_debug.arcs = true,
            "--debug-barricade" => options.thaum_debug.barricade = true,
            "--debug-wisps" => options.thaum_debug.wisps = true,
            "--debug-cast" => {
                let text = args.next().unwrap_or_default();
                match exa_game::thaum::debug_cast::DebugCast::parse(&text) {
                    Some(cast) => options.debug_casts.push(cast),
                    None => {
                        eprintln!("--debug-cast: cannot read {text:?} (slot@frame[~release])");
                        return Err(AppExit::from_code(2));
                    }
                }
            }
            "--debug-scan" => options.debug_scan = args.next().and_then(|v| v.parse().ok()),
            "--debug-slot" => options.debug_slot = args.next().and_then(|v| v.parse().ok()),
            "--debug-portal-use" => {
                options.debug_portal_use = args.next().and_then(|v| v.parse().ok());
            }
            "--debug-exit" => options.debug_exit = args.next().and_then(|v| v.parse().ok()),
            "--debug-bubble" => {
                let text = args.next().unwrap_or_default();
                match exa_game::effects::bubble_draw::DebugBubbleAt::parse(&text) {
                    Some(at) => options.debug_bubble = Some(at),
                    None => {
                        eprintln!("--debug-bubble: cannot read {text:?} (frame[,hold])");
                        return Err(AppExit::from_code(2));
                    }
                }
            }
            "--hurt-casters" => {
                options.hurt_casters = args.next().and_then(|v| v.parse().ok());
            }
            "--debug-force-cast" => {
                options.thaum_debug.cast_every =
                    args.next().and_then(|v| v.parse().ok()).unwrap_or(4);
            }
            "--powers" => {
                let list = args.next().unwrap_or_default();
                match exa_game::thaum::cast::parse_power_list(&list) {
                    Some(powers) => options.powers = powers,
                    None => {
                        eprintln!("--powers: cannot read {list:?} (id,id,...)");
                        return Err(AppExit::from_code(2));
                    }
                }
            }
            "--opponent-feral" => {
                options.opponent = true;
                options.opponent_feral = args
                    .next()
                    .and_then(|v| v.parse().ok())
                    .filter(|f: &f32| f.is_finite())
            }
            "--feral" => {
                options.feral = args
                    .next()
                    .and_then(|v| v.parse().ok())
                    .filter(|f: &f32| f.is_finite())
            }
            "--perks" => {
                let list = args.next().unwrap_or_default();
                match parse_perks(&list) {
                    Some(p) => options.perks = p,
                    None => {
                        eprintln!("--perks: cannot read {list:?} (remise,feint,...)");
                        return Err(AppExit::from_code(2));
                    }
                }
            }
            "--outfit" => {
                options.outfit = args
                    .next()
                    .unwrap_or_default()
                    .split(',')
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty())
                    .collect();
            }
            "--wheel" => {
                let list = args.next().unwrap_or_default();
                match parse_wheels(&list) {
                    Some(w) => options.wheels = w,
                    None => {
                        eprintln!("--wheel: cannot read {list:?} (delta@frame,...)");
                        return Err(AppExit::from_code(2));
                    }
                }
            }
            "--debug-hint" => options.debug_hint = args.next(),
            "--drag-at" => {
                let list = args.next().unwrap_or_default();
                match parse_drags_at(&list) {
                    Some(d) => options.drags_at = d,
                    None => {
                        eprintln!("--drag-at: cannot read {list:?} (x,y>x,y@frame;...)");
                        return Err(AppExit::from_code(2));
                    }
                }
            }
            "--click-at" => {
                let list = args.next().unwrap_or_default();
                match parse_clicks_at(&list) {
                    Some(c) => options.clicks_at = c,
                    None => {
                        eprintln!("--click-at: cannot read {list:?} (x,y@frame;...)");
                        return Err(AppExit::from_code(2));
                    }
                }
            }
            "--hub-arsenal" => {
                let list = args.next().unwrap_or_default();
                match parse_clicks(&list) {
                    Some(items) => options.hub_arsenal = items,
                    None => {
                        eprintln!("--hub-arsenal: cannot read {list:?} (id,id,...)");
                        return Err(AppExit::from_code(2));
                    }
                }
            }
            "--hub-stash" => {
                let list = args.next().unwrap_or_default();
                match parse_clicks(&list) {
                    Some(items) => options.hub_stash = items,
                    None => {
                        eprintln!("--hub-stash: cannot read {list:?} (id,id,...)");
                        return Err(AppExit::from_code(2));
                    }
                }
            }
            "--hub-enter" => {
                let value = args.next().unwrap_or_default();
                match value
                    .split(',')
                    .map(|slot| slot.trim().parse::<usize>().ok())
                    .collect::<Option<Vec<usize>>>()
                {
                    Some(slots) if !slots.is_empty() => options.hub_enter = slots,
                    _ => {
                        eprintln!("--hub-enter: cannot read {value:?} (slot,...)");
                        return Err(AppExit::from_code(2));
                    }
                }
            }
            "--hub-emblem" => options.hub_emblem = args.next(),
            "--hub-employee-kit" => {
                let value = args.next().unwrap_or_default();
                match parse_employee_kit(&value) {
                    Some(kit) => options.hub_employee_kit.push(kit),
                    None => {
                        eprintln!("--hub-employee-kit: cannot read {value:?} (NAME:id,id,...)");
                        return Err(AppExit::from_code(2));
                    }
                }
            }
            "--click" => {
                let list = args.next().unwrap_or_default();
                match parse_clicks(&list) {
                    Some(c) => options.clicks = c,
                    None => {
                        eprintln!("--click: cannot read {list:?} (frame,...)");
                        return Err(AppExit::from_code(2));
                    }
                }
            }
            "--character-use" => {
                let text = args.next().unwrap_or_default();
                match exa_game::character_use::CharacterUseScript::parse(&text) {
                    Some(script) => options.character_use = script,
                    None => {
                        eprintln!("--character-use: cannot read {text:?} (ID@FRAME[+],...)");
                        return Err(AppExit::from_code(2));
                    }
                }
            }
            "--encounter-script" => {
                options.encounter_script = args.next().unwrap_or_default().into_bytes();
            }
            "--game-event" => {
                let list = args.next().unwrap_or_default();
                match exa_game::game_event_live::GameEventScript::parse(&list) {
                    Some(script) => options.game_events = Some(script),
                    None => {
                        eprintln!("--game-event: cannot read {list:?} (CODE@FRAME,...)");
                        return Err(AppExit::from_code(2));
                    }
                }
            }
            "--figure-drag" | "--figure-card" => {
                let text = args.next().unwrap_or_default();
                let ok = if a == "--figure-drag" {
                    exa_game::figure_pick::FigureScript::parse_drag(&text)
                        .map(|d| options.figure.drag = Some(d))
                } else {
                    exa_game::figure_pick::FigureScript::parse_card(&text)
                        .map(|c| options.figure.card = Some(c))
                };
                if ok.is_none() {
                    eprintln!("{a}: cannot read {text:?} (FROM>TO@FRAME or AT@FRAME)");
                    return Err(AppExit::from_code(2));
                }
            }
            "--kit-use" => {
                let text = args.next().unwrap_or_default();
                match exa_game::use_cursor::KitScript::parse(&text) {
                    Some(script) => options.kit_use = script,
                    None => {
                        eprintln!("--kit-use: cannot read {text:?} (clean|repair:ID@FRAME,...)");
                        return Err(AppExit::from_code(2));
                    }
                }
            }
            "--use-item" | "--gui-drop" | "--doll-drop" | "--item-card" | "--double-click" => {
                let text = args.next().unwrap_or_default();
                let ok =
                    match a.as_str() {
                        "--item-card" => exa_game::item_card::CardScript::parse(&text)
                            .map(|s| options.item_card = s),
                        "--use-item" => exa_game::use_cursor::UseScript::parse(&text)
                            .map(|s| options.use_item = s),
                        "--double-click" => exa_game::use_cursor::DoubleClickScript::parse(&text)
                            .map(|s| options.double_click = s),
                        "--gui-drop" => exa_game::gui_drop::GuiDropScript::parse(&text)
                            .map(|s| options.gui_drop = s),
                        _ => exa_game::doll_view::DollDropScript::parse(&text)
                            .map(|s| options.doll_drop = s),
                    };
                if ok.is_none() {
                    eprintln!("{a}: cannot read {text:?} (ID@FRAME)");
                    return Err(AppExit::from_code(2));
                }
            }
            "--object-click" => {
                let list = args.next().unwrap_or_default();
                match exa_game::object_click::ScriptedObjectClick::parse_list(&list) {
                    Some(c) => options.object_clicks = c,
                    None => {
                        eprintln!("--object-click: cannot read {list:?} (frame[d][l][#id],...)");
                        return Err(AppExit::from_code(2));
                    }
                }
            }
            "--save-dir" => options.save_dir = args.next().map(std::path::PathBuf::from),
            "--pad-press" => {
                let list = args.next().unwrap_or_default();
                match exa_game::gamepad::ScriptedPad::parse(&list) {
                    Some(pad) => options.pad_press = Some(pad),
                    None => {
                        eprintln!("--pad-press: cannot read {list:?} (name@frame,...)");
                        return Err(AppExit::from_code(2));
                    }
                }
            }
            "--save-at" => {
                let list = args.next().unwrap_or_default();
                match list
                    .split(',')
                    .map(|frame| frame.trim().parse::<u32>().ok())
                    .collect::<Option<Vec<u32>>>()
                {
                    Some(frames) => options.save_at = frames,
                    None => {
                        eprintln!("--save-at: cannot read {list:?} (frame,...)");
                        return Err(AppExit::from_code(2));
                    }
                }
            }
            "--open-saves" => {
                let word = args.next().unwrap_or_default();
                options.open_saves = match word.as_str() {
                    "story" => Some(exa_game::save_screen::STORY),
                    "arena" => Some(exa_game::save_screen::ARENA),
                    _ => {
                        eprintln!("--open-saves: story or arena, not {word:?}");
                        return Err(AppExit::from_code(2));
                    }
                };
            }
            "--portal-reset" => {
                let word = args.next().unwrap_or_default();
                options.portal_reset = match word.as_str() {
                    "yes" => Some(true),
                    "no" => Some(false),
                    _ => {
                        eprintln!("--portal-reset: yes or no, not {word:?}");
                        return Err(AppExit::from_code(2));
                    }
                };
            }
            "--saves-press" => {
                let list = args.next().unwrap_or_default();
                let targets: Option<Vec<_>> = list
                    .split(',')
                    .map(exa_game::save_screen::press_target)
                    .collect();
                match targets {
                    Some(targets) => options.saves_press = targets,
                    None => {
                        eprintln!(
                            "--saves-press: cannot read {list:?} (previous, next, delete, toggle, continue, back, confirm, cancel)"
                        );
                        return Err(AppExit::from_code(2));
                    }
                }
            }
            "--load-slot" => {
                let text = args.next().unwrap_or_default();
                let (number, kind) = text.split_once(':').unwrap_or((text.as_str(), "save"));
                match (number.parse::<u32>(), kind) {
                    (Ok(n), "save" | "checkpoint") if (1..=999).contains(&n) => {
                        options.load_slot = Some((n, kind == "checkpoint"));
                    }
                    _ => {
                        eprintln!("--load-slot: cannot read {text:?} (1-999[:save|:checkpoint])");
                        return Err(AppExit::from_code(2));
                    }
                }
            }
            "--arena-slot" => {
                let text = args.next().unwrap_or_default();
                match text.parse::<u32>() {
                    Ok(number) if (1..=999).contains(&number) => options.arena_slot = Some(number),
                    _ => {
                        eprintln!("--arena-slot: cannot read {text:?} (1-999)");
                        return Err(AppExit::from_code(2));
                    }
                }
            }
            "--level-change" => {
                let list = args.next().unwrap_or_default();
                match parse_level_changes(&list) {
                    Some(changes) => options.level_changes = changes,
                    None => {
                        eprintln!("--level-change: cannot read {list:?} (level@frame,...)");
                        return Err(AppExit::from_code(2));
                    }
                }
            }
            "--debug-wound" => {
                let text = args.next().unwrap_or_default();
                match exa_character::blood::DebugWound::parse(&text) {
                    Some(w) => options.debug_wounds.push(w),
                    None => {
                        eprintln!(
                            "--debug-wound: cannot read {text:?} (bone,radius_cm[,dx,dy,dz])"
                        );
                        return Err(AppExit::from_code(2));
                    }
                }
            }
            "--debug-spray" => {
                let text = args.next().unwrap_or_default();
                match exa_character::spray::DebugSpray::parse(&text) {
                    Some(s) => options.debug_sprays.push(s),
                    None => {
                        eprintln!("--debug-spray: cannot read {text:?} (bone,R[,dx,dy,dz])");
                        return Err(AppExit::from_code(2));
                    }
                }
            }
            "--weapon-blood" => {
                let text = args.next().unwrap_or_default();
                match exa_character::blood::DebugWeaponBlood::parse(&text) {
                    Some(b) => options.weapon_blood = Some(b),
                    None => {
                        eprintln!("--weapon-blood: cannot read {text:?} (a number from 0 to 1)");
                        return Err(AppExit::from_code(2));
                    }
                }
            }
            "--ev" => options.ev100 = args.next().and_then(|v| v.parse().ok()).unwrap_or(6.0),
            "--frames" => {
                options.frames = args.next().and_then(|v| v.parse().ok()).unwrap_or(90);
                options.frames_given = true;
            }
            "--camera" => {
                let v: Vec<f32> = args
                    .next()
                    .unwrap_or_default()
                    .split(',')
                    .filter_map(|x| x.trim().parse().ok())
                    .collect();
                if let Ok(pose) = <[f32; 5]>::try_from(v.as_slice()) {
                    options.camera = Some(pose);
                }
            }
            "--searcher" => {
                let v = args.next().unwrap_or_default();
                let id = match v.strip_prefix("0x") {
                    Some(hex) => u32::from_str_radix(hex, 16).ok(),
                    None => v.parse().ok(),
                };
                if id.is_none() {
                    eprintln!("--searcher: cannot read {v:?} (a record id)");
                }
                options.searcher = id;
            }
            "--searcher-shots" => {
                options.searcher_shots = args.next().map(std::path::PathBuf::from);
            }
            "--spawn-race" => {
                let v = args.next().unwrap_or_default();
                let parsed = v.split_once('@').and_then(|(race, at)| {
                    let race: u8 = race.trim().parse().ok()?;
                    let at: Vec<f32> = at
                        .split(',')
                        .filter_map(|x| x.trim().parse().ok())
                        .collect();
                    Some((race, <[f32; 3]>::try_from(at.as_slice()).ok()?))
                });
                match parsed {
                    Some(spawn) => options.spawn_races.push(spawn),
                    None => eprintln!("--spawn-race: cannot read {v:?} (n@x,y,z)"),
                }
            }
            "--fire" => {
                let v: Vec<f32> = args
                    .next()
                    .unwrap_or_default()
                    .split(',')
                    .filter_map(|x| x.trim().parse().ok())
                    .collect();
                match v.as_slice() {
                    [x, y, z] => options.fires.push(([*x, *y, *z], 0.8)),
                    [x, y, z, size] => options.fires.push(([*x, *y, *z], *size)),
                    _ => eprintln!("--fire: cannot read {v:?} (x,y,z[,size])"),
                }
            }
            "--corpse" => {
                let v: Vec<f32> = args
                    .next()
                    .unwrap_or_default()
                    .split(',')
                    .filter_map(|x| x.trim().parse().ok())
                    .collect();
                match <[f32; 3]>::try_from(v.as_slice()) {
                    Ok(at) => options.corpses.push(at),
                    Err(_) => eprintln!("--corpse: cannot read {v:?} (x,y,z)"),
                }
            }
            "--at" | "--torch" | "--debug-path" => {
                let v: Vec<f32> = args
                    .next()
                    .unwrap_or_default()
                    .split(',')
                    .filter_map(|x| x.trim().parse().ok())
                    .collect();
                let point = <[f32; 3]>::try_from(v.as_slice()).ok();
                match a.as_str() {
                    "--at" => options.at = point,
                    "--torch" => options.torch = point,
                    _ => options.debug_path = point,
                }
            }
            _ => positional.push(a),
        }
    }
    let view = match positional
        .iter()
        .map(String::as_str)
        .collect::<Vec<_>>()
        .as_slice()
    {
        ["level", name] => View::Level((*name).to_string()),
        ["model", pack, entry @ ..] if !entry.is_empty() => View::Model {
            pack: (*pack).to_string(),
            entry: entry.join(" "),
        },
        ["texture", name] => View::Texture((*name).to_string()),
        ["play", name] => View::Play((*name).to_string()),
        ["character"] => View::Character {
            motion: "Default/Walk".into(),
        },
        ["character", motion @ ..] => View::Character {
            motion: motion.join(" "),
        },
        [] => View::Texture("humandiff".into()),
        _ => return Err(usage()),
    };
    let sources = [
        options.human_sheet.is_some(),
        options.appearance.profile.is_some(),
        options.appearance.seed.is_some(),
    ];
    if options.appearance.motion.is_some()
        && (options.human_sheet.is_some()
            || !matches!(view, View::Character { .. } | View::Play(_)))
    {
        eprintln!("hair motion requires an animated character or play view");
        return Err(AppExit::from_code(2));
    }
    if sources.contains(&true)
        && (sources.iter().filter(|&&set| set).count() > 1
            || !matches!(view, View::Character { .. })
            || options.race.unwrap_or(0) != exa_character::HUMAN)
    {
        eprintln!("choose one seed, profile or sheet in the human character view");
        return Err(AppExit::from_code(2));
    }
    Ok((options, view, game_dir))
}

/// Where the frames go: a window, an offscreen image, or nowhere (a
/// headless check: no window, no GPU, no audio device).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Shell {
    Display,
    #[cfg_attr(not(test), allow(dead_code))]
    Headless,
}

/// Builds the game's App from the parsed command line, as `main` runs it
/// (the checks in `app_skips_test` build it headless). `data` is the opened
/// installation; without one (a data-free check) `Game` is left out.
fn build_app(
    mut options: Options,
    view: View,
    data: Option<GameData>,
    shell: Shell,
) -> Result<(App, Option<user_settings::UserSettings>), AppExit> {
    let user = match &data {
        Some(data) if !options.no_settings => user_settings::load(&data.project().name),
        _ => None,
    };
    if let Some(user) = &user {
        user.apply_to(&mut options);
    }
    if options.offscreen.is_some() {
        // A grid quadrant: a window-sized image, never full screen.
        options.size = Some(options.size.unwrap_or((1280, 720)));
        options.fullscreen = false;
        options.window_at = None;
        options.no_vsync = true;
    }
    // The settings screen's options as the launcher starts with them; its
    // plugin applies the renderer, audio and window parts.
    let hardware = if let Some(user) = &user {
        let mut hardware = user.hardware(
            options.fullscreen,
            options.size,
            options.no_vsync,
            options.no_supersample,
            options.no_fps,
        );
        if options.benchmark {
            hardware.start_benchmark();
        } else if user.first_run && options.offscreen.is_none() && options.screenshot.is_none() {
            // The first run's auto-detection, stored when it ends. Grid
            // quadrants and screenshot runs keep their settings unmeasured.
            hardware.first_run_detection();
        }
        Some(hardware)
    } else {
        None
    };
    let trace = match options
        .trace
        .as_deref()
        .map(exa_game::trace::BodyTrace::create)
    {
        Some(Err(e)) => {
            eprintln!("cannot write the trace: {e}");
            return Err(AppExit::from_code(2));
        }
        Some(Ok(t)) => Some(t.every_body(options.trace_all)),
        None => None,
    };
    let joint_trace = match options
        .joint_trace
        .as_deref()
        .map(exa_game::joint_trace::JointTrace::create)
    {
        Some(Err(e)) => {
            eprintln!("cannot write the joint trace: {e}");
            return Err(AppExit::from_code(2));
        }
        Some(Ok(t)) => Some(t),
        None => None,
    };
    let pair_trace = match options
        .pair_trace
        .as_deref()
        .map(exa_game::pair_trace::PairTrace::create)
    {
        Some(Err(e)) => {
            eprintln!("cannot write the pair trace: {e}");
            return Err(AppExit::from_code(2));
        }
        Some(Ok(t)) => Some(t),
        None => None,
    };

    if let Some(seed) = options.env_seed {
        // The outdoor presets' draws read this seed instead of the clock.
        exa_world::environment::fix_seed(seed);
        eprintln!("env seed: the outdoor sun and weather draw from {seed:#010x}");
    }
    let fixed_frames = options.fixed_frames;
    if fixed_frames {
        // The arena's draws reseed from a performance counter: a repeatable
        // run reads a fixed one.
        exa_game::arena_match::fix_counter(FIXED_COUNTER_READING);
        // Background jobs are waited for when a frame polls them, and the
        // load's frame budgets are lifted: the frame a result lands in and
        // the loading screen's length repeat from run to run.
        exa_physics::job_wait::wait_for_jobs();
    }
    let schedule_ambiguities = options.schedule_ambiguities;
    let mut app = App::new();
    if exa_physics::exit_trace::enabled() {
        // Dropped first with the frame's world: where its teardown starts.
        app.insert_resource(exa_physics::exit_trace::ExitTraceMarker::<0>(
            exa_physics::exit_trace::DropStage("the frame world's first resource"),
        ));
    }
    // The original holds a background window to 32 ms a frame (about 31 a
    // second) and runs the foreground one as fast as its pacing allows.
    // Winit's low-power reactive mode wakes on the window's own events and
    // otherwise waits 32 ms. Unattended runs (a screenshot, fixed frames)
    // keep running at full speed in the background.
    let unattended = shell == Shell::Headless
        || options.screenshot.is_some()
        || options.fixed_frames
        || options.offscreen.is_some();
    app.insert_resource(bevy::winit::WinitSettings {
        focused_mode: bevy::winit::UpdateMode::Continuous,
        unfocused_mode: if unattended {
            bevy::winit::UpdateMode::Continuous
        } else {
            bevy::winit::UpdateMode::reactive_low_power(std::time::Duration::from_millis(
                exa_game::frame::UNFOCUSED_INTERVAL_MS as u64,
            ))
        },
    });
    if let Some(trace) = trace {
        app.insert_resource(trace);
    }
    if let Some(ticks) = options.spawn_watch {
        app.insert_resource(exa_game::limp::SpawnWatchTicks(ticks));
    }
    if !options.debug_wounds.is_empty() {
        app.insert_resource(exa_character::blood::DebugWounds(
            options.debug_wounds.clone(),
        ));
    }
    if !options.debug_sprays.is_empty() {
        app.insert_resource(exa_character::spray::DebugSprays(
            options.debug_sprays.clone(),
        ));
    }
    if let Some(blood) = options.weapon_blood {
        app.insert_resource(blood);
    }
    if let Some(item) = options.ability_item {
        app.insert_resource(item);
    }
    if options.thaum_debug != exa_game::thaum::live::ThaumDebug::default() {
        app.insert_resource(options.thaum_debug);
    }
    if let Some(trace) = joint_trace {
        app.insert_resource(trace);
    }
    if let Some(path) = options.draw_trace.as_deref() {
        match draw_trace::DrawTrace::create(path) {
            Ok(trace) => {
                app.insert_resource(trace);
            }
            Err(e) => {
                eprintln!("cannot write the draw trace: {e}");
                return Err(AppExit::from_code(2));
            }
        }
    }
    app.add_plugins(draw_trace::DrawTracePlugin);
    if let Some(path) = options.frame_digest.as_deref() {
        match frame_digest::FrameDigest::create(path) {
            Ok(digest) => {
                app.insert_resource(digest);
            }
            Err(e) => {
                eprintln!("cannot write the frame digest: {e}");
                return Err(AppExit::from_code(2));
            }
        }
    }
    app.add_plugins(frame_digest::FrameDigestPlugin);
    if let Some(trace) = pair_trace {
        app.insert_resource(trace);
    }
    // The original's level-6 box for a graphics device that cannot run
    // the renderer, captioned with the window's title.
    message_box::install_gpu_failure_box(WINDOW_TITLE, !unattended);
    // The engine's message hook: its level-6 and level-7 boxes, and the
    // log file beside the settings files.
    message_box::install_log_boxes(!unattended);
    if !options.no_settings
        && let Some(folder) = user_settings::folder()
        && let Some(data) = &data
    {
        exa_game::engine_log::set_log_file(Some(exa_game::engine_log::log_file_path(
            &folder,
            &data.project().name,
        )));
    }
    let offscreen = options.offscreen.clone();
    let mut plugins = DefaultPlugins
            .set(WindowPlugin {
                primary_window: Some(Window {
                    title: WINDOW_TITLE.into(),
                    // The Wayland app id (X11 class): without one, GNOME
                    // names the window "Unknown" in its dialogs.
                    name: Some("exarust".into()),
                    // The original's default window when the settings name
                    // no size: 1600 x 1080. Offscreen, the image's pixels.
                    resolution: if offscreen.is_some() {
                        let (w, h) = options.size.unwrap_or((1280, 720));
                        bevy::window::WindowResolution::new(w, h).with_scale_factor_override(1.0)
                    } else {
                        options.size.unwrap_or((1600, 1080)).into()
                    },
                    // The original's track-size minimum.
                    resize_constraints: bevy::window::WindowResizeConstraints {
                        min_width: exa_game::window::MIN_WINDOW_SIZE.x as f32,
                        min_height: exa_game::window::MIN_WINDOW_SIZE.y as f32,
                        ..default()
                    },
                    position: window_at(&options)
                        .map(|(x, y)| bevy::window::WindowPosition::At(IVec2::new(x, y)))
                        .unwrap_or_default(),
                    // A tiled test run (a quadrant position) draws without a frame,
                    // so four windows read as one split screen.
                    decorations: window_at(&options).is_none(),
                    mode: frame_loop::launch_window_mode(options.fullscreen),
                    // Swap interval 1 (adaptive while Exarust's frames are
                    // slower than the display) or 0.
                    present_mode: exa_game::window::present_mode(
                        !options.no_vsync,
                        exa_game::window::ADAPTIVE_VSYNC,
                    ),
                    ..default()
                }),
                ..default()
            })
            // Every task-pool thread enters the engine's floating-point
            // mode as it starts, as the original's threads do.
            .set(bevy::app::TaskPoolPlugin {
                task_pool_options: exa_physics::float_mode::task_pool_options(),
            })
            // A stalled frame breaks the ALSA stream, and rodio then
            // reports the same error in a tight loop (gigabytes of log).
            .set(bevy::log::LogPlugin {
                filter: format!("{},rodio::stream=off", bevy::log::DEFAULT_FILTER),
                ..default()
            });
    if options.fixed_frames && shell != Shell::Headless {
        // A scripted run compiles each new pipeline in the frame that asks
        // for it: compiled on the task pool, a mesh whose material needs a
        // new pipeline variant (a bloodied or stained skin, a power's
        // effect) is left out of the frames until its compile finishes,
        // which differs from run to run.
        plugins = plugins.set(bevy::render::RenderPlugin {
            synchronous_pipeline_compilation: true,
            ..default()
        });
    }
    if shell == Shell::Headless {
        // No OS window, no renderer and nothing to run the frames: the
        // check updates the App itself. The primary window stays (as
        // offscreen) for the systems that read its size.
        plugins = plugins
            .disable::<bevy::winit::WinitPlugin>()
            .set(bevy::render::RenderPlugin {
                render_creation: bevy::render::settings::WgpuSettings {
                    backends: None,
                    ..default()
                }
                .into(),
                ..default()
            });
        app.add_plugins(plugins);
    } else if let Some(path) = &offscreen {
        // No OS window: Bevy's schedule runner drives the frames (the
        // frame-rate cap paces them) and the cameras draw into an image.
        let (w, h) = options.size.unwrap_or((1280, 720));
        plugins = plugins.disable::<bevy::winit::WinitPlugin>();
        app.add_plugins((
            plugins,
            bevy::app::ScheduleRunnerPlugin::run_loop(std::time::Duration::ZERO),
        ))
        .add_plugins(offscreen::OffscreenPlugin {
            path: path.clone(),
            size: UVec2::new(w, h),
            // A scripted run repeats only without the host's mouse.
            ignore_input: options.fixed_frames,
            // A scripted run's frames reach the frame file at a fixed lag.
            lockstep_readback: options.fixed_frames,
        });
    } else {
        app.add_plugins(plugins);
    }
    exa_render::material::LIST_DEPTH_BIAS.store(
        !options.no_list_depth_bias,
        std::sync::atomic::Ordering::Relaxed,
    );
    // `--debug-lights` lists around the camera in a level view.
    let level_view = matches!(view, View::Level(_));
    if let Some(data) = data {
        app.insert_resource(Game(Arc::new(data)));
    }
    app.add_plugins(exa_game::GamePlugin)
        .insert_resource(exa_game::flow::BootToMenu(false))
        .insert_resource(view)
        .insert_resource(options.gi)
        .insert_resource(exa_ui::ShowFps(!options.no_fps))
        .insert_resource(exa_game::splash::SplashAtStart(options.splash))
        .insert_resource(exa_game::gui_screens::DebugGuiForm {
            enabled: options.debug_gui_form,
        })
        .insert_resource(exa_game::gui_screens::DebugRecordHint(
            options.debug_hint.clone(),
        ))
        .insert_resource(exa_game::settings_form::OpenSettingsOnLoad {
            page: options.open_settings,
            done: false,
        })
        .insert_resource({
            let mut flow = exa_game::flow::Flow::default();
            flow.versus = options.versus;
            flow
        })
        .insert_resource(exa_game::creator_screen::OpenCreatorOnLoad {
            word: options.open_creator.clone(),
            done: false,
        })
        .insert_resource(exa_game::gui_screens::DebugOpenContainer(
            options.open_container,
        ))
        .insert_resource(exa_game::gui_screens::DebugOpenLoot(options.open_loot))
        .insert_resource(exa_ui::ScriptedPointer(options.cursor.map(Vec2::from)))
        .insert_resource(exa_render::cube_shadows::PointShadows(!options.no_shadows))
        .insert_resource(exa_render::cube_shadows::CubeLids(!options.no_cube_lids))
        .insert_resource(exa_world::scene_live::SectorCull(!options.no_sector_cull))
        .insert_resource(exa_world::scene_live::AliasLinks(!options.no_alias_links))
        .insert_resource(exa_render::sector_walk::SectorScissors {
            enabled: !options.no_sector_scissor,
            ..default()
        })
        .insert_resource(exa_render::sector_walk::DrawSectors {
            registration_order: !options.no_registration_order,
            ..default()
        })
        .insert_resource(exa_world::shadow_links::RoomLightGate(
            !options.no_room_lights,
        ))
        .insert_resource(exa_world::sun_shadow::SunShadowFit(
            !options.bevy_sun_cascades,
        ))
        .insert_resource(exa_game::body_overlay::BodyOverlay {
            on: options.debug_bodies,
            ..default()
        })
        .insert_resource(exa_world::nav::NavOverlay {
            on: options.debug_nav,
        })
        .insert_resource(exa_game::light_probe::DebugLights(options.debug_lights))
        .insert_resource(exa_game::light_probe::DebugLightsAtCamera(level_view))
        .insert_resource(exa_game::torch::FloorTorch(
            options
                .floor_torch
                .as_deref()
                .map(exa_game::torch::floor_torch_transform),
        ))
        .insert_resource(exa_world::nav::NavRefreshMoved(options.nav_refresh_moved));
    if let Some(id) = options.searcher {
        app.insert_resource(exa_game::npc_search::DebugSearcher(id));
    }
    if let Some(dir) = options.searcher_shots.clone() {
        app.insert_resource(exa_game::npc_search::SearchShots::into(dir));
    }
    app.insert_resource(match options.debug_path {
        Some(goal) => exa_game::path_probe::PathProbe::to(Vec3::from(goal)),
        None => exa_game::path_probe::PathProbe::default(),
    })
    .insert_resource(
        exa_game::sim_control::SimControl::scripted(
            options.sim_speed.unwrap_or(1.0),
            options.pause_at_tick,
            // Centimetres on the command line.
            options.pause_on_stretch.map(|cm| cm / 100.0),
        )
        .after_jet(options.pause_after_jet)
        .with_pause_on_hit(options.pause_on_hit)
        .with_pause_after_collapse(options.pause_after_collapse),
    )
    .insert_resource(exa_game::object_click::ObjectClickScript(
        options.object_clicks.clone(),
    ))
    .insert_resource(exa_game::role_scripts::ExtraEncounterScript(
        options.encounter_script.clone(),
    ))
    .insert_resource(exa_world::room_view::DoorToggle {
        at_frame: options.toggle_door,
    })
    .insert_resource(options.use_item)
    .insert_resource(options.double_click)
    .insert_resource(options.kit_use.clone())
    .insert_resource(options.gui_drop.clone())
    .insert_resource(options.item_card)
    .insert_resource(exa_game::thaum::debug_cast::DebugCasts(
        options.debug_casts.clone(),
    ))
    .insert_resource(exa_game::teleporters::DebugScan {
        scan: options.debug_scan,
        slot: options.debug_slot,
    })
    .insert_resource(exa_game::effects::bubble_draw::DebugBubble(
        options.debug_bubble,
    ))
    .insert_resource(exa_game::effects::portal::DebugPortalUse(
        options.debug_portal_use,
    ))
    .insert_resource(exa_game::zone_scripts::DebugExit(options.debug_exit))
    .insert_resource(options.doll_drop.clone())
    .insert_resource(options.character_use.clone())
    .insert_resource(options.figure.clone())
    .insert_resource(exa_game::save_live::ScriptedSaves(options.save_at.clone()));
    if options.story_session {
        app.insert_resource(exa_game::flow::StorySession);
    }
    if options.new_game.is_some() {
        app.insert_resource(exa_game::new_game::NewGameOnLoad {
            game: options.new_game,
            done: false,
        });
    }
    if options.sync_content {
        app.insert_resource(exa_game::content_requests::ContentStreamOff);
    }
    if let Some(script) = &options.game_events {
        app.insert_resource(script.clone());
    }
    if let Some(pad) = &options.pad_press {
        app.insert_resource(pad.clone());
    }
    if let Some(dir) = &options.save_dir {
        app.insert_resource(exa_game::save_live::SaveFolder(dir.clone()));
        if let Some(number) = options.arena_slot {
            app.insert_resource(exa_game::save_live::ArenaSlotLoad { number });
        }
        app.insert_resource(exa_game::save_screen::ScriptedSaveScreen {
            open: options
                .open_saves
                .or(options.load_slot.map(|_| exa_game::save_screen::STORY)),
            load: options.load_slot,
            done: false,
            portal_reset: options.portal_reset,
            reset_frames: 0,
            presses: options.saves_press.clone(),
            press_frames: 0,
        });
    }
    // The simulation's own world (`exa_physics::sim_app`).
    app.add_plugins(exa_physics::sim_app::SimShellPlugin {
        // Free of the frame, as the original's thread, unless asked for
        // lockstep. Scripted runs stay in lockstep: `--fixed-frames`
        // repeats tick for tick only when the frame drives the steps.
        mode: if !options.sim_lockstep
            && !options.sim_inline
            && !options.no_sim_bridge
            && !options.fixed_frames
        {
            exa_physics::sim_app::SimMode::Free
        } else if options.sim_inline {
            exa_physics::sim_app::SimMode::Inline
        } else {
            exa_physics::sim_app::SimMode::Thread
        },
    });
    if !options.no_sim_bridge {
        // Stage 3: the fixed step's schedules run in the simulation's world,
        // every type they touch copied across each step.
        use bevy::ecs::schedule::ScheduleLabel;
        app.add_plugins(exa_physics::sim_bridge::SimBridgePlugin {
            extra: vec![
                exa_physics::body::CharacterTick.intern(),
                exa_ai::BrainChain.intern(),
            ],
        });
    }
    if let Some(path) = options.sim_boundary.clone() {
        app.insert_resource(sim_boundary::SimBoundaryPath(path));
    }
    app.add_plugins(exa_physics::sim_digest::SimDigestPlugin);
    if let Some(path) = options.sim_digest.clone() {
        app.insert_resource(exa_physics::sim_digest::SimDigestPath(path));
    }
    if options.spectate {
        app.insert_resource(exa_game::spectate::SpectateOnLoad);
    }
    // Game time holds behind the loading screen, as in the original; the
    // old `--hold-loading` flag is kept and changes nothing.
    app.add_systems(PreUpdate, frame_loop::hold_while_loading);
    app.insert_resource(options).add_plugins((
        frame_loop::FrameLoopPlugin,
        sim_boundary::SimBoundaryPlugin,
        viewer::ViewerPlugin,
        column::ColumnPlugin,
        map_panel::MapPanelPlugin,
        profiler::ProfilerPlugin,
    ));
    if let Some(hardware) = &hardware {
        app.insert_resource(exa_render::quality::ShadowQuality(
            hardware.live.shadow_quality,
        ))
        .insert_resource(exa_render::quality::MultisampleSetting(
            hardware.live.multisample,
        ))
        .insert_resource(exa_render::supersample::SuperSampling(
            hardware.live.supersample > 0,
        ))
        .insert_resource(exa_audio::MusicSetting {
            enabled: hardware.live.music,
        })
        .insert_resource(hardware.clone());
    }
    if let Some(user) = &user {
        if let Some(bindings) = user.bindings() {
            app.insert_resource(bindings);
        }
        app.insert_resource(exa_game::commands::KeyCommands::of_hotkeys(
            &user.settings.hotkeys,
        ));
        app.insert_resource(exa_game::flow::UnlockSettings::from_store(&user.store))
            .insert_resource(exa_game::experience_live::AccountExperience::from_store(
                &user.store,
            ))
            .insert_resource(user.clone())
            .add_systems(
                Update,
                (
                    user_settings::gui_size_from_display.in_set(exa_physics::FramePhase::Gui),
                    // The settings files are written after the frame's changes.
                    (
                        user_settings::save_applied_bindings,
                        user_settings::write_flow_settings,
                    )
                        .in_set(exa_physics::FramePhase::Capture),
                ),
            );
    }
    app.add_systems(Startup, register_debug_commands);
    if schedule_ambiguities {
        // A debug aid: the systems that touch the same data with no order
        // between them, logged as each schedule is built: the fixed step's,
        // the brains' chain, and the frame's (whose writers of the same
        // transforms would otherwise win by thread timing).
        use bevy::ecs::schedule::ScheduleLabel;
        for label in [
            FixedUpdate.intern(),
            exa_ai::BrainChain.intern(),
            Update.intern(),
            PostUpdate.intern(),
        ] {
            app.edit_schedule(label, |schedule| {
                schedule.set_build_settings(bevy::ecs::schedule::ScheduleBuildSettings {
                    ambiguity_detection: bevy::ecs::schedule::LogLevel::Warn,
                    ..Default::default()
                });
            });
        }
    }
    if std::env::var("EXA_FRAME_EXECUTOR").is_ok_and(|v| v == "single") {
        // A debug aid: the frame's schedules run their systems one at a
        // time, in the schedule's order, so systems that touch the same
        // data with no order between them run in the same order every run.
        use bevy::ecs::schedule::ScheduleLabel;
        for label in [Update.intern(), PostUpdate.intern()] {
            app.edit_schedule(label, |schedule| {
                schedule.set_executor(bevy::ecs::schedule::SingleThreadedExecutor::new());
            });
        }
    }
    if fixed_frames {
        // The startup systems run one at a time, in the schedule's order: a
        // spawn takes its entity's id when it is queued, so the startup's
        // parallel spawners (the GUI's nodes, the camera, the level's root)
        // would otherwise number their entities in thread order.
        use bevy::ecs::schedule::ScheduleLabel;
        for label in [PreStartup.intern(), Startup.intern(), PostStartup.intern()] {
            app.edit_schedule(label, |schedule| {
                schedule.set_executor(bevy::ecs::schedule::SingleThreadedExecutor::new());
            });
        }
        // The characters are dressed in one frame, in spawn order, so their
        // garments and held items (and those items' bodies, which the solver
        // walks in entity order) take the same ids every run.
        app.insert_resource(exa_character::DressAtOnce);
        // Whatever a frame took, it advances game time by 1/60 s: the frames'
        // clocks and the ticks they run repeat from run to run.
        app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
            std::time::Duration::from_secs_f64(1.0 / 60.0),
        ));
    }
    if exa_physics::exit_trace::enabled() {
        use exa_physics::exit_trace::{DropStage, ExitTraceMarker, mark_exit_read};
        app.insert_resource(ExitTraceMarker::<1>(DropStage(
            "the frame world's last resource",
        )))
        .add_systems(Last, mark_exit_read);
        if let Some(render) = app.get_sub_app_mut(bevy::render::RenderApp) {
            render.insert_resource(ExitTraceMarker::<2>(DropStage("the render world")));
        }
    }
    Ok((app, user))
}

/// The window position from `--window-at`, else `EXA_WINDOW_AT`.
fn window_at(options: &Options) -> Option<(i32, i32)> {
    options.window_at.or_else(|| {
        std::env::var("EXA_WINDOW_AT")
            .ok()
            .as_deref()
            .and_then(parse_window_at)
    })
}

/// Reads `X,Y` for `--window-at` / `EXA_WINDOW_AT`.
fn parse_window_at(text: &str) -> Option<(i32, i32)> {
    let (x, y) = text.split_once(',')?;
    Some((x.trim().parse().ok()?, y.trim().parse().ok()?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn perks_are_read_by_name() {
        use exa_formats::characters::Perk;
        let perks = parse_perks("Remise, feint").unwrap();
        assert_eq!(
            perks.iter().collect::<Vec<_>>(),
            [Perk::Remise, Perk::Feint]
        );
        assert!(parse_perks("").unwrap().is_empty());
        assert_eq!(parse_perks("remise,parry"), None);
    }

    #[test]
    fn scripted_presses_are_read() {
        let key = |key, at: u32| (Press::Key(key), at..at + 1);
        let button = |button, at: u32| (Press::Button(button), at..at + 1);
        assert_eq!(
            parse_presses(".@400, P@500,F3@1,]@2,[@3,Tab@4,f@5,LMB@6,RMB@7,MMB@8,Esc@9"),
            Some(vec![
                key(KeyCode::Period, 400),
                key(KeyCode::KeyP, 500),
                key(KeyCode::F3, 1),
                key(KeyCode::BracketRight, 2),
                key(KeyCode::BracketLeft, 3),
                key(KeyCode::Tab, 4),
                key(KeyCode::KeyF, 5),
                button(MouseButton::Left, 6),
                button(MouseButton::Right, 7),
                button(MouseButton::Middle, 8),
                key(KeyCode::Escape, 9),
            ])
        );
        assert_eq!(parse_presses(""), Some(vec![]));
        // The digit row, for the power bar's slots.
        assert_eq!(
            parse_presses("C@60,1@70,Q@80"),
            Some(vec![
                key(KeyCode::KeyC, 60),
                key(KeyCode::Digit1, 70),
                key(KeyCode::KeyQ, 80),
            ])
        );
        assert_eq!(parse_clicks("300, 420,540"), Some(vec![300, 420, 540]));
        assert_eq!(parse_clicks("300,x"), None);
        assert_eq!(
            parse_clicks_at("10,20@30; 1.5,2@4"),
            Some(vec![([10.0, 20.0], 30), ([1.5, 2.0], 4)])
        );
        assert_eq!(parse_clicks_at("10,20"), None);
        assert_eq!(
            parse_wheels("-120@5, 240@9"),
            Some(vec![(-120, 5), (240, 9)])
        );
        assert_eq!(
            parse_drags_at("10,20>30,40@50"),
            Some(vec![([10.0, 20.0], [30.0, 40.0], 50, 80)])
        );
        assert_eq!(
            parse_drags_at("1,2>3,4@5-9"),
            Some(vec![([1.0, 2.0], [3.0, 4.0], 5, 9)])
        );
        assert_eq!(parse_drags_at("10,20@50"), None);
        assert_eq!(
            parse_employee_kit("Brom:5,7"),
            Some(("Brom".to_string(), vec![5, 7]))
        );
        assert_eq!(parse_employee_kit(":5"), None);
        assert_eq!(parse_employee_kit("Brom:x"), None);
        assert_eq!(
            parse_level_changes("arenahub@200, arena1@450"),
            Some(vec![("arenahub".into(), 200), ("arena1".into(), 450)])
        );
        assert_eq!(parse_level_changes("arenahub"), None);
        assert_eq!(parse_level_changes("@20"), None);
        for bad in [
            "P", "P@x", "F13@1", "esc@2", "@3", "lmb@4", "XMB@5", "RMB@5-5", "RMB@9-4", "W@1-x",
        ] {
            assert_eq!(parse_presses(bad), None, "{bad}");
        }
    }

    #[test]
    fn the_frame_rate_cap_is_read() {
        assert_eq!(parse_max_fps("60"), Some(60));
        assert_eq!(parse_max_fps("0"), Some(0));
        assert_eq!(parse_max_fps("auto"), Some(-1));
        for bad in ["-1", "x", "", "60.0"] {
            assert_eq!(parse_max_fps(bad), None, "{bad}");
        }
    }

    #[test]
    fn scripted_holds_and_mouse_buttons_are_read() {
        assert_eq!(
            parse_presses("RMB@100-400,Ctrl@50-60,LMB@7,Shift@10-20"),
            Some(vec![
                (Press::Button(MouseButton::Right), 100..400),
                (Press::Key(KeyCode::ControlLeft), 50..60),
                (Press::Button(MouseButton::Left), 7..8),
                (Press::Key(KeyCode::ShiftLeft), 10..20),
            ])
        );
    }
}
