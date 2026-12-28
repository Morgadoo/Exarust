//! The scene body generator: an arena fighter, a company entrant or a hub
//! NPC built from a spawn plan.
//!
//! A plan is plain data: the record it looks like (or the shipped actor
//! template its record comes from), where it stands, its team and role
//! words, its condition words and the item its main hand shows. The
//! generator builds the body the game's placed characters use: the body
//! model morphed by the record's physique and the garments the dress pass
//! merges around it, its skinned parts and skin look, the held item's
//! model, the physical body whose `Physical` the limp plugin turns into the
//! simulated ragdoll, its record data, its possessions and its brain — the
//! duellist AI for a match opponent, or the placed-character brain for a
//! company entrant or a hub NPC.
//!
//! A body is removed through [`SceneCommand::Despawn`]: the root with its
//! whole subtree is despawned (a character keeps nothing in the rapier
//! world).
//!
//! An arena opponent takes a [`BodyLook::Generated`] plan: the spawn writes
//! its own character record with [`crate::arena_records::generated_record`]
//! (the random NPC pass and the outfit tables built from the object
//! database), then dresses the merged mesh from that record. The Beast takes
//! a [`BodyLook::Beast`] plan: the spawn writes its Ogre record with its
//! tier's hand item and worn pieces ([`crate::arena_records::beast_record`]).
//! Before each generated or Beast record the shared sequence is reseeded
//! from the performance counter, as the original does. The actor templates
//! (`opponent01`…`opponent16`, `arenashpkp`) remain a company entrant's and
//! the hub specialists' stand-ins where the original reads a saved record
//! Exarust does not keep yet [guess]; the hub shopkeeper is the exact
//! `arenashpkp` template.
//!
//! Evidence: the arena's generic and hire-list spawn routines, the manager
//! and hub placements and the round setup (`arena_spawn`, `match_layout`),
//! plus the character spawn path the level's placed characters use.

use bevy::prelude::*;
use exa_assets::{Game, GameData, ModelCache, ModelLoader, PackKind, SkinLook, model};
use exa_formats::characters::{CharacterRecord, ID_MASK};
use exa_formats::objdb::Item;
use exa_formats::races::{Race, RaceBody};
use exa_physics::body::{BodyStats, RaceMuscles};

use crate::arena_outfit::{ItemFacts, Lcg, OutfitTables, ProfessionCatalog};
use crate::arena_records::{GeneratedFighter, beast_record, generated_record};
use crate::arena_spawn::{
    BeastPlan, GenericPlan, HirePlan, HubBodyPlan, OPPONENT_TEAM, PLAYER_TEAM, SPAWN_DAMAGE,
    SPAWN_HEALTH,
};
use crate::match_layout::{BehaviourReset, OPPONENT_BEHAVIOUR, Place};

/// How far above the given feet point a body's root stands, metres: the
/// placed-character spawn's lift.
pub const BODY_RISE: f32 = 0.05;
/// The actor templates a body without a generated record stands in with.
pub const FIGHTER_TEMPLATES: [&str; 16] = [
    "opponent01",
    "opponent02",
    "opponent03",
    "opponent04",
    "opponent05",
    "opponent06",
    "opponent07",
    "opponent08",
    "opponent09",
    "opponent10",
    "opponent11",
    "opponent12",
    "opponent13",
    "opponent14",
    "opponent15",
    "opponent16",
];
/// The hub shopkeeper's shipped actor template.
pub const SHOPKEEPER_TEMPLATE: &str = "arenashpkp";

/// What a plan's record is.
#[derive(Clone, Debug, PartialEq)]
pub enum BodyLook {
    /// A record the plan carries.
    Record(Box<CharacterRecord>),
    /// A shipped actor template, named as `actors.rpk` stores it.
    Actor(String),
    /// A fighter the generator writes a record for from the arena's random
    /// NPC and outfit passes (an arena opponent).
    Generated(GeneratedFighter),
    /// The Beast at its tier (1 through 5): an Ogre record with the tier's
    /// items.
    Beast(u32),
    /// A company entrant's match copy: the stand-in template's record (the
    /// career keeps no body of its own [guess]) with the member's skills,
    /// fighting skill and match kit written over it.
    Company(Box<CompanyCopy>),
}

/// A company entrant's look: the template it stands in with and the match
/// copy the match start writes over it.
#[derive(Clone, Debug, PartialEq)]
pub struct CompanyCopy {
    pub template: String,
    pub copy: crate::hirelings::MatchCopy,
}

/// Writes a match copy over a record, as the match start does on its copy
/// of a participant's record: the six skills, the fighting skill, and the
/// kit put on with the underwear rule. The copy carries no inventory and
/// no loadouts (the original empties both lists before it copies).
pub fn put_match_copy<'a>(
    record: &mut CharacterRecord,
    copy: &crate::hirelings::MatchCopy,
    find: impl Fn(u32) -> Option<&'a Item>,
) {
    for (skill, (xp, techniques)) in record
        .skills
        .iter_mut()
        .zip(copy.skill_xp.iter().zip(&copy.techniques))
    {
        skill.points = *xp;
        skill.techniques = *techniques;
    }
    record.combat_skill = copy.combat_skill;
    record.inventory.clear();
    record.loadouts.clear();
    let mut data = exa_character::record::CharacterData::of_record(std::mem::take(record));
    data.apply_loadout(&copy.kit, find);
    *record = data.record;
}

/// Which brain drives a scene body.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BodyBrain {
    /// The duellist AI alone (a practice partner), which engages after
    /// this many milliseconds (0: at once).
    Duellist { reaction_ms: u32 },
    /// A placed-character brain: a match fighter, a company entrant or a
    /// hub NPC; its target pass picks its foe.
    Npc,
}

/// One scene body the generator builds.
#[derive(Clone, Debug, PartialEq)]
pub struct SceneBodyPlan {
    /// Where its record comes from.
    pub look: BodyLook,
    /// Its name, overriding the record's when set.
    pub name: Option<String>,
    /// Its character id, as the AI and the report log know it.
    pub id: u32,
    /// Its feet point, metres.
    pub at: Vec3,
    /// Its facing, radians.
    pub yaw: f32,
    /// Its team word.
    pub team: u32,
    /// The role ids added to its roles.
    pub roles: Vec<u32>,
    /// Its roles are cleared before the plan's are added (the arena start
    /// clears a fighter's and adds its own; a hub body keeps its record's).
    pub clear_roles: bool,
    /// Its red health as a share of its maximum, 0…1.
    pub health: f32,
    /// A company entrant's saved health word: the spawn sets red and
    /// yellow from it as the original does
    /// ([`crate::arena_match::health_from_word`]), not from [`Self::health`].
    pub health_word: Option<u16>,
    /// Its first condition word (a generated opponent's damage word).
    pub damage: f32,
    /// Its second condition word (a generated opponent's health word).
    pub condition_health: f32,
    /// The item its main hand shows, replacing the record's (a drawn weapon
    /// variant's item id).
    pub weapon: Option<u32>,
    /// What drives it.
    pub brain: BodyBrain,
    /// Its first action, on the game clock, ms.
    pub act_at_ms: u32,
    /// The behaviour reset the spawn writes, when the caller has one.
    pub behaviour: Option<BehaviourReset>,
    /// The practice spawn: the record's first three traits are overwritten
    /// before the body and its brain are built ([`crate::prelude::practice_opponent`]).
    pub practice: bool,
    /// The arena spawners' floor snap: the spawn casts `at` onto the
    /// level's floor with the line cast and stands the body 5 cm over the
    /// hit ([`exa_world::start::arena_snap`]); a miss keeps `at`.
    pub snap: bool,
}

impl SceneBodyPlan {
    /// The health a body of maximum `max` spawns at: a company entrant's
    /// saved word as the original's health set computes it (the maximum
    /// times the word times 1/65535 in double, stored as single), else
    /// the plan's share of the maximum.
    #[must_use]
    pub fn start_health(&self, max: f32) -> f32 {
        match self.health_word {
            Some(word) => crate::arena_match::health_from_word(word, max),
            None => max * self.health,
        }
    }

    /// A plan from a place (centimetres) with the arena's defaults.
    fn base(place: &Place) -> Self {
        Self {
            look: BodyLook::Record(Box::default()),
            name: None,
            id: 0,
            at: Vec3::from_array(place.position) / 100.0,
            yaw: place.forward[0].atan2(place.forward[2]),
            team: OPPONENT_TEAM,
            roles: Vec::new(),
            clear_roles: true,
            health: 1.0,
            health_word: None,
            damage: SPAWN_DAMAGE,
            condition_health: SPAWN_HEALTH,
            weapon: None,
            brain: BodyBrain::Duellist { reaction_ms: 0 },
            act_at_ms: 0,
            behaviour: None,
            practice: false,
            snap: false,
        }
    }

    /// The plan's template name, when its record is an actor.
    #[must_use]
    pub fn actor(&self) -> Option<&str> {
        match &self.look {
            BodyLook::Actor(name) => Some(name),
            BodyLook::Record(_)
            | BodyLook::Generated(_)
            | BodyLook::Beast(_)
            | BodyLook::Company(_) => None,
        }
    }
}

/// The template a body without a generated record stands in with: the
/// Beast, a company entrant and a hub specialist, picked from the level and
/// the gear tier so a card of bodies is not one face [guess]. Generated
/// arena opponents no longer use a template; they write their own record.
#[must_use]
pub fn fighter_template(level: i32, tier: i32) -> &'static str {
    let level = level.clamp(0, 5) as usize;
    let tier = tier.clamp(0, 5) as usize;
    FIGHTER_TEMPLATES[(level * 2 + tier) % FIGHTER_TEMPLATES.len()]
}

/// A generated opponent's plan: team 2, the hostile role, the spawn's health
/// and damage words, the duellist brain and the match's action grace.
///
/// The plan asks the spawn for a generated record at `plan`'s level and
/// outfit level.
#[must_use]
pub fn opponent_plan(
    plan: GenericPlan,
    place: &Place,
    role: u32,
    now_ms: u32,
    act_grace_ms: u32,
) -> SceneBodyPlan {
    let mut body = SceneBodyPlan::base(place);
    // The original writes the fighter's own record: the random NPC pass at
    // the match's level, dressed by the level-derived outfit.
    body.look = BodyLook::Generated(GeneratedFighter::generic(plan));
    body.team = OPPONENT_TEAM;
    body.roles = vec![role];
    // The original's body takes the id its freshly written record gets; this
    // tag is the id the match tick reads for a non-company body, whose falls
    // are not resolved [guess].
    body.id = u32::try_from(plan.level).unwrap_or(0).wrapping_add(1);
    body.damage = plan.damage;
    body.condition_health = plan.health;
    body.act_at_ms = now_ms.wrapping_add(act_grace_ms);
    body.behaviour = Some(OPPONENT_BEHAVIOUR);
    // Every match fighter thinks with its own brain: the target pass picks
    // its foe among the other sides, with or without the player.
    body.brain = BodyBrain::Npc;
    // The generic and the profile spawners snap their place to the floor.
    body.snap = true;
    body
}

/// How long a practice partner waits before it acts, added to the clock.
const PRACTICE_PARTNER_ACT_MS: u32 = 3_000;

/// A practice partner: the named actor template (`opponent01` and the rest),
/// standing at the fixed place (identity facing, feet at 5 cm up and 107 cm
/// along z) with the practice role. Its first action is three seconds after
/// `now_ms`. The spawn overwrites the record's first three traits before the
/// brain is built. A name the templates do not have spawns nothing.
#[must_use]
pub fn practice_partner_plan(name: &str, now_ms: u32) -> SceneBodyPlan {
    let mut body = SceneBodyPlan::base(&Place {
        position: crate::prelude::PRACTICE_SPOT,
        forward: [0.0, 0.0, 1.0],
    });
    body.look = BodyLook::Actor(name.to_string());
    body.name = Some(name.to_string());
    // The same role the practice player is given. This spawn writes no team
    // word; the plan's opponent team keeps it off the player's side.
    body.roles = vec![0x10];
    body.act_at_ms = now_ms.wrapping_add(PRACTICE_PARTNER_ACT_MS);
    body.practice = true;
    body
}

/// A hire-list opponent's plan: the profile's level byte is the event's gear
/// tier; `weapon` is the event row's drawn variant, put in the generated
/// record's main hand before the outfit pass.
#[must_use]
pub fn hire_opponent_plan(
    plan: HirePlan,
    place: &Place,
    role: u32,
    weapon: Option<u32>,
    now_ms: u32,
    act_grace_ms: u32,
) -> SceneBodyPlan {
    let mut body = opponent_plan(
        GenericPlan {
            level: plan.stat_level,
            outfit_level: i32::from(plan.outfit.level()),
            warmth: 0.0,
            health: SPAWN_HEALTH,
            damage: SPAWN_DAMAGE,
        },
        place,
        role,
        now_ms,
        act_grace_ms,
    );
    body.look = BodyLook::Generated(GeneratedFighter::hire(plan, weapon));
    body.id = u32::try_from(plan.stat_level).unwrap_or(0).wrapping_add(1);
    body.weapon = weapon;
    body
}

/// A hire-list opponent armed from the event's weapon row: the variant is
/// drawn while its record is generated (after the random NPC pass, from the
/// reseeded sequence), so the plan names no weapon of its own and the
/// record's main hand shows the drawn one.
#[must_use]
pub fn hire_row_plan(
    plan: HirePlan,
    place: &Place,
    role: u32,
    row: [u32; 3],
    now_ms: u32,
    act_grace_ms: u32,
) -> SceneBodyPlan {
    let mut body = hire_opponent_plan(plan, place, role, None, now_ms, act_grace_ms);
    body.look = BodyLook::Generated(GeneratedFighter::hire_from_row(plan, row));
    body
}

/// The Beast's plan at `tier`: its team and hostile role at the opponent's
/// place.
///
/// The spawn writes the Beast's own record (the Ogre race, the tier's hand
/// item and worn pieces, see [`crate::arena_records::beast_record`]).
#[must_use]
pub fn beast_scene_plan(tier: u32, place: &Place, now_ms: u32, act_grace_ms: u32) -> SceneBodyPlan {
    let plan: BeastPlan = crate::arena_spawn::beast_plan(tier, 0.0);
    let mut body = SceneBodyPlan::base(place);
    body.look = BodyLook::Beast(tier);
    body.team = plan.team;
    body.roles = vec![plan.role];
    body.id = plan.body;
    body.damage = plan.damage;
    body.condition_health = plan.health;
    body.act_at_ms = now_ms.wrapping_add(act_grace_ms);
    body.behaviour = Some(OPPONENT_BEHAVIOUR);
    body.brain = BodyBrain::Npc;
    // The Beast's spawner snaps its place to the floor.
    body.snap = true;
    body
}

/// A company entrant's plan: the player's side, the manager's role word and
/// the match's action grace.
///
/// The entrant's body is the employee's record, which the career keeps
/// only as its member: with a match copy ([`crate::hirelings::match_copy`])
/// the body is the stand-in template named after the member [guess] with
/// the copy's skills and kit written over it; without one (the manager,
/// whose own kit the career does not keep) the template alone.
#[must_use]
pub fn company_plan(
    member: Option<(&str, u16)>,
    copy: Option<crate::hirelings::MatchCopy>,
    place: &Place,
    role: u32,
    id: u32,
    now_ms: u32,
    act_grace_ms: u32,
) -> SceneBodyPlan {
    let mut body = SceneBodyPlan::base(place);
    let template = fighter_template(0, 0).to_string();
    body.look = match copy {
        Some(copy) => BodyLook::Company(Box::new(CompanyCopy { template, copy })),
        None => BodyLook::Actor(template),
    };
    body.name = member.map(|(name, _)| name.to_string());
    body.team = PLAYER_TEAM;
    body.roles = vec![role];
    body.id = id;
    body.health = member.map_or(1.0, |(_, health)| f32::from(health) / f32::from(u16::MAX));
    body.health_word = member.map(|(_, health)| health);
    body.damage = SPAWN_HEALTH;
    body.condition_health = SPAWN_HEALTH;
    body.brain = BodyBrain::Npc;
    body.act_at_ms = now_ms.wrapping_add(act_grace_ms);
    // The company entrant's placement snaps its place to the floor.
    body.snap = true;
    body
}

/// A hub body's plan from its placement: `arenashpkp` for the shopkeeper,
/// the stand-in template for a specialist.
///
/// The placement's yaw is already in radians (`arena_spawn::yaw_radians`).
#[must_use]
pub fn hub_body_plan(placement: &HubBodyPlan, shopkeeper: bool) -> SceneBodyPlan {
    let forward = [placement.yaw.sin(), 0.0, placement.yaw.cos()];
    let mut body = SceneBodyPlan::base(&Place {
        position: placement.position,
        forward,
    });
    body.look = BodyLook::Actor(if shopkeeper {
        SHOPKEEPER_TEMPLATE.to_string()
    } else {
        fighter_template(0, 0).to_string()
    });
    body.yaw = placement.yaw;
    body.team = PLAYER_TEAM;
    body.roles = placement.roles.to_vec();
    body.clear_roles = false;
    body.damage = placement.damage;
    body.condition_health = placement.health;
    body.brain = BodyBrain::Npc;
    body
}

/// A body the generator placed, as the match and the hub read it.
#[derive(Component, Debug, Clone, PartialEq)]
pub struct SceneFighter {
    /// Its team word.
    pub team: u32,
    /// The company's side (the plan's team is the player's).
    pub company: bool,
    /// Its character id.
    pub id: u32,
    /// The plan's first condition word.
    pub damage: f32,
    /// The plan's second condition word.
    pub condition_health: f32,
    /// Its first action, on the game clock.
    pub act_at_ms: u32,
    /// The behaviour reset the spawn wrote, kept for the systems that will
    /// apply it to a live behaviour state.
    pub behaviour: Option<BehaviourReset>,
}

/// What a spawned body came to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SpawnedBody {
    /// The character root (the body model is its child).
    pub root: Entity,
    /// The body model the parts hang from.
    pub model: Entity,
}

/// What the generator needs from the running game.
pub struct SpawnContext<'a> {
    /// The game the body model, the skin and the actor templates read.
    pub game: &'a Game,
    pub loader: &'a mut ModelLoader<'a>,
    /// The game's object database, as the spawn resolves items by id.
    pub items: &'a [Item],
    /// The arena's outfit tables, built from the same item facts.
    pub outfits: &'a OutfitTables,
    /// The profession grid the random NPC pass spends experience on.
    pub professions: &'a mut ProfessionCatalog,
    /// The variant index the next random NPC avoids, shared across spawns.
    pub previous_variant: &'a mut u32,
    /// The shipped race table.
    pub races: &'a [Race],
    /// The actor templates, read once and kept across spawns.
    pub actors: &'a mut crate::prelude::ActorCache,
    /// The role database the roles read.
    pub book: &'a exa_formats::roles::RoleDb,
    /// The player the duellists rate.
    pub player: Entity,
    /// The game clock the plan's action time is read against, ms.
    pub now_ms: u32,
    /// The jitter generator the brains draw from, kept across spawns.
    pub roll: &'a mut u32,
    /// The seed the shared sequence restarts from before each generated or
    /// Beast record: the performance counter's low 32 bits byte-reversed in
    /// the game ([`clock_seed`]), a fixed word in the tests.
    pub clock_seed: fn() -> u32,
}

/// The original's clock reseed: the performance counter's low 32 bits with
/// their bytes reversed.
#[must_use]
pub fn clock_seed() -> u32 {
    crate::career::roll_from_counter(crate::arena_match::counter_now())
}

/// The item a record's reference names in the game's object database.
fn item_of(items: &[Item], id: u32) -> Option<&Item> {
    items.iter().find(|item| item.id == id & ID_MASK)
}

/// The item a scene body wears or holds. An actor template's local id is one
/// of that template's own items; every other id is the game's, with the
/// database bits stripped. A generated or saved record has no own list.
fn resolve_item<'a>(items: &'a [Item], own: &'a [Item], actor: bool, id: u32) -> Option<&'a Item> {
    if actor {
        crate::prelude::template_item(own, items, id)
    } else {
        item_of(items, id)
    }
}

/// Loads a saved record's health pools onto `fighter`, as the spawn's last
/// write does. Returns the state flags, with the potion bit when the record
/// names an expiry.
fn apply_saved_pools(
    record: &exa_formats::characters::CharacterRecord,
    fighter: &mut exa_combat::Fighter,
) -> exa_combat::StateFlags {
    let mut flags = exa_combat::StateFlags::default();
    let mut focus = 1.0;
    crate::save_live::restore_body_health(record, fighter, &mut flags, &mut focus);
    flags
}

/// Builds a scene body from its plan. `None` when the record's body model
/// cannot be loaded.
///
/// The model carries everything the level's placed characters carry; the
/// root carries the capsule the other characters collide with.
pub fn spawn_scene_body(
    commands: &mut Commands,
    context: &mut SpawnContext<'_>,
    plan: &SceneBodyPlan,
) -> Option<SpawnedBody> {
    let mut record = match &plan.look {
        BodyLook::Record(record) => record.as_ref().clone(),
        BodyLook::Actor(name) => context.actors.template(context.game, name, false)?,
        BodyLook::Generated(fighter) => {
            // The original reseeds the shared randomiser from the clock
            // before each generated body; the draws after it continue from
            // where the generation left the sequence.
            let mut lcg = Lcg::new((context.clock_seed)());
            let record = generated_record(
                fighter,
                &mut lcg,
                context.outfits,
                context.professions,
                context.previous_variant,
            );
            *context.roll = lcg.state();
            record
        }
        BodyLook::Beast(tier) => {
            let mut lcg = Lcg::new((context.clock_seed)());
            let record = beast_record(*tier, &mut lcg, context.professions);
            *context.roll = lcg.state();
            record
        }
        BodyLook::Company(company) => {
            let mut record = context
                .actors
                .template(context.game, &company.template, false)?;
            put_match_copy(&mut record, &company.copy, |id| item_of(context.items, id));
            info!(
                "company copy over {}: hands {:?}, worn {:?}, fighting skill {}",
                company.template,
                record.hands.map(|hand| hand.id),
                record.worn.iter().map(|worn| worn.id).collect::<Vec<_>>(),
                record.combat_skill
            );
            record
        }
    };
    if let Some(name) = &plan.name {
        record.name = name.clone();
    }
    if plan.id != 0 {
        record.id = plan.id;
    }
    // Written before the body and its brain are built. The fourth trait stays.
    if plan.practice {
        record = crate::prelude::practice_opponent(record).record;
    }
    // An actor template's local ids name the items after its record, not the
    // game items of those numbers (opponent01's 2, 3 and 4 are its trousers,
    // shirt and sandals).
    let (actor, own) = if let BodyLook::Actor(name) = &plan.look {
        (true, context.actors.own_items(context.game, name))
    } else {
        (false, Vec::new())
    };
    let race = exa_formats::races::of_character(context.races, record.race);
    let model_name = race.map_or_else(|| model::BODY_MODEL.to_string(), |r| r.model());
    let moveset = race.map_or("Default", |r| r.moveset()).to_string();
    let morph = exa_assets::BodyMorph::of_model(
        &model_name,
        exa_formats::morph::Physique::of_record(&record),
    );
    let body = context
        .loader
        .morphed_model(PackKind::Resource, &model_name, Some(&morph))?;
    let texture_detail = context.loader.cache.textures.settings().texture_detail;
    let (skin_look, skin_composite) = character_skin_at(
        texture_detail,
        &context.game.0,
        &model_name,
        &record,
        race.map_or(0, |r| r.look),
        &morph.physique,
        record.id ^ 0x51ED_270B,
    );
    // The model build loads the worn items only for a race whose look
    // word dresses it (the built-in record's does not).
    let dressed = race.is_some_and(exa_formats::races::Race::wears_apparel);
    let stats = exa_formats::character_stats::CharacterStats::derive(
        &record,
        race,
        exa_formats::character_stats::Spawn {
            story: false,
            dead: false,
        },
    )
    .with_encumbrance(exa_formats::encumbrance::of_record(&record, |id| {
        resolve_item(context.items, &own, actor, id)
    }));
    let look = exa_world::record_look(&record, |id| resolve_item(context.items, &own, actor, id));
    let root = commands
        .spawn((
            Transform::from_translation(plan.at + Vec3::Y * BODY_RISE),
            Visibility::default(),
            Name::new(record.name.clone()),
            exa_world::room_view::RoomTracked,
            exa_world::level_lifecycle::LevelEntity,
            exa_physics::CharacterBody::default(),
        ))
        .id();
    let (model_entity, nodes) = exa_world::spawn_model_nodes(commands, &body, None);
    let divisor = exa_formats::races::body_of_character(context.races, record.race).mass_divisor;
    for (index, &node) in nodes.iter().enumerate() {
        if let Some(bone) =
            exa_formats::rsq::bone_index(&body.nodes[index].name).filter(|&bone| bone >= 1)
        {
            commands.entity(node).insert(exa_anim::BodyPart {
                bone,
                rest: body.nodes[index].transform,
            });
            // A numbered node with its own body chunk (the demon's tail and
            // wings) keeps it for the body builder.
            if let Some(rigid) = &body.nodes[index].rigid {
                commands
                    .entity(node)
                    .insert(crate::limp::own_part_body(rigid, divisor));
            }
        }
    }
    let equip = exa_character::spawn::equip_hands(&record, |hand, r| {
        let item = look.hands.get(hand)?.as_ref()?;
        Some(exa_character::spawn::HandEntry {
            model: item.model.clone(),
            weapon: item.weapon,
            shield: item.shield,
            shield_record: resolve_item(context.items, &own, actor, r.id).and_then(|i| i.shield),
            torch: item.torch,
        })
    });
    // The equip and attach passes: the moveset's hands, the main weapon's
    // flip, the half-sword hold and the off hand's shield or second weapon.
    let hands = exa_character::offhand::insert_equipped(&mut commands.entity(model_entity), &equip);
    let mut fighter = exa_combat::Fighter::of_stats(race, stats).with_perks(record.perks());
    // The armour pass's special kinds, for the arena's generated fighters
    // as for the level's: kind 2 grants the second wind, 3/4/6 register
    // their item effects, 5 wards the mind, 7 quickens the focus.
    let specials = exa_formats::encumbrance::WornSpecials::of_record(&record, |id| {
        resolve_item(context.items, &own, actor, id)
    });
    fighter.second_wind.granted = specials.second_wind;
    // The gauntlets' weightless share, which the dressing's holding pass
    // reads.
    fighter.stats.weightless = specials.weightless;
    if let Some(effects) = crate::item_effects::WornEffects::of_specials(&specials, stats.rules.0) {
        commands.entity(model_entity).insert(effects);
    }
    if specials
        .effects
        .iter()
        .any(|item| item.special == exa_formats::objdb::Burden::GOLEM_SUIT)
    {
        commands.entity(model_entity).insert(exa_combat::GolemSuit);
    }
    if specials.mind_ward {
        commands
            .entity(model_entity)
            .insert(exa_ai::brain::MindWarded);
    }
    fighter.health.yellow = plan.start_health(fighter.health.max);
    fighter.health.red = fighter.health.yellow;
    // A saved record's pools are the spawn's last write. A generated body
    // keeps the plan's share; its record was just rolled and is not a save.
    let saved_flags =
        matches!(plan.look, BodyLook::Record(_)).then(|| apply_saved_pools(&record, &mut fighter));
    let worn = look
        .worn
        .iter()
        .filter(|_| dressed)
        .map(|worn| exa_character::Garment {
            model: worn.model.clone(),
            appearance: worn.appearance,
            hides: Some(worn.hides),
            armour: worn.armour,
        })
        .collect();
    let race_body = exa_formats::races::body_of_character(context.races, record.race);
    commands.entity(model_entity).insert((
        Transform::from_rotation(Quat::from_rotation_y(plan.yaw)),
        exa_anim::Animator::new(&moveset, "Idle"),
        hands,
        exa_character::record::CharacterData::of_record(record.clone()),
        exa_character::Outfit(worn),
        fighter,
        exa_items::possession::Possessions::of_record(&record),
        race.map_or_else(
            exa_character::RaceWeaponry::default,
            exa_character::RaceWeaponry::of_race,
        ),
        morph,
        skin_look,
        exa_assets::BodyModel(model_name.clone()),
        exa_character::hair::Hair {
            style: if race.is_some_and(|r| r.look & exa_formats::races::LOOK_HAIR != 0) {
                record.hair_style
            } else {
                0
            },
            colour: [
                record.hair_colour[0],
                record.hair_colour[1],
                record.hair_colour[2],
            ],
            feral: exa_character::look::build_feral(&record),
            light_variant: record.profession_rest & 0x1_0000 != 0,
            head_word: look.worn.iter().fold(0, |word, worn| word | worn.head_word),
        },
        exa_physics::body::Physical {
            race: RaceMuscles {
                hovers: race.is_some_and(|r| r.flags & exa_formats::races::HOVERS != 0),
                ..character_muscles(&race_body, &stats)
            },
            stats: body_stats(&stats),
            ..default()
        },
        ChildOf(root),
    ));
    // The kit passes copy through this database. Only an entry that actually
    // parsed one is "loaded": an empty stand-in would clear own ids.
    if let BodyLook::Actor(name) = &plan.look
        && let Some(database) = context.actors.own_database(context.game, name)
        && (!database.base.entries().is_empty() || !database.local.entries().is_empty())
    {
        commands
            .entity(model_entity)
            .insert(crate::save_kit::OwnDatabase(database));
    }
    if let Some(flags) = saved_flags.filter(|flags| flags.0 != 0) {
        commands.entity(model_entity).insert(flags);
    }
    if let Some(job) = skin_composite {
        commands.entity(model_entity).insert(job);
    }
    // The main hand's weapon: the plan's drawn variant replaces the record's
    // item and keeps its own weapon data.
    let weapon = plan
        .weapon
        .and_then(|id| item_of(context.items, id))
        .map(|item| (item.model.clone(), item.weapon))
        .or(look.held);
    if let Some((model, weapon)) = weapon {
        commands
            .entity(model_entity)
            .insert(exa_character::Wielded { model, weapon });
    }
    let mut roles = if plan.clear_roles {
        exa_ai::roles::Roles::default()
    } else {
        exa_ai::roles::Roles::of_record(&record, context.book)
    };
    for role in &plan.roles {
        roles.add(context.book, *role);
    }
    commands.entity(model_entity).insert((
        roles,
        exa_ai::brain::CharacterId(record.id),
        exa_ai::combatant::Combatant::default(),
    ));
    if let Some(former) = exa_ai::roles::FormerLevel::of_origin(record.origin) {
        commands.entity(model_entity).insert(former);
    }
    match plan.brain {
        BodyBrain::Duellist { reaction_ms } => {
            let mut duellist = exa_ai::Duellist::new(context.player);
            // The plan's first action is the original's AI clock: an
            // opponent it puts in the future engages then, not on the frame
            // it is built.
            let delay = plan.act_at_ms.saturating_sub(context.now_ms);
            duellist.reaction_ms = reaction_ms.max(delay);
            if duellist.reaction_ms == 0 {
                duellist.engaged = true;
            } else {
                duellist.engage_at_ms = Some(plan.act_at_ms.into());
            }
            // A practice partner's brain is built from the traits just written.
            // Other duellists still wait for a brain of their own.
            if plan.practice {
                duellist.personality = Some(exa_ai::personality::personality(
                    record.combat_skill,
                    record.traits,
                    record.feral,
                    false,
                    context.roll,
                ));
            }
            commands.entity(model_entity).insert(duellist);
        }
        BodyBrain::Npc => {
            // The brain's target pass picks its foe and enters the fight
            // (the match's grace on the AI timers delays only the idle
            // look's glances).
            let duellist = exa_ai::Duellist::new(context.player);
            // Its relations hold what the role database rates each other
            // character by (a scene body without them rates everyone 0).
            commands.entity(model_entity).insert((
                exa_ai::brain::Npc::of_record(&record, context.roll),
                exa_ai::Mind::new(0.0),
                duellist,
                exa_ai::roles::Relations::default(),
            ));
            insert_powers(commands, model_entity, &record, &specials);
        }
    }
    commands.entity(model_entity).insert(SceneFighter {
        team: plan.team,
        company: plan.team == PLAYER_TEAM,
        id: record.id,
        damage: plan.damage,
        condition_health: plan.condition_health,
        act_at_ms: plan.act_at_ms,
        behaviour: plan.behaviour,
    });
    Some(SpawnedBody {
        root,
        model: model_entity,
    })
}

/// Gives a body its record's powers, as the level's placed characters do.
fn insert_powers(
    commands: &mut Commands,
    fighter: Entity,
    record: &exa_formats::characters::CharacterRecord,
    specials: &exa_formats::encumbrance::WornSpecials,
) {
    let Some(mut caster) = crate::thaum::cast::PowerCaster::of_character(record) else {
        return;
    };
    caster.apply_worn(specials);
    if caster.known.is_empty() {
        return;
    }
    commands
        .entity(fighter)
        .insert((caster, exa_ai::DuelPowers::default()));
}

/// A character's skin look and the composite job its generated maps come
/// from: the record's tone, look seed, beard and physique layers with the
/// race's look word. `seed` starts the generator that replaces a zero look
/// seed, as the original draws one. The maps are
/// [`exa_character::factory::PIXEL_FORMAT`]'s side; the game's own bodies
/// take the user's texture detail ([`character_skin_at`]).
pub fn character_skin(
    game: &GameData,
    model_name: &str,
    record: &CharacterRecord,
    look_word: u32,
    physique: &exa_formats::morph::Physique,
    seed: u32,
) -> (SkinLook, Option<exa_assets::SkinCompositeJob>) {
    character_skin_at(
        exa_character::factory::PIXEL_FORMAT,
        game,
        model_name,
        record,
        look_word,
        physique,
        seed,
    )
}

/// [`character_skin`] at the texture detail `texture_detail`: the skin
/// job's side is 512 below 3 and 1024 from 3, as the original's job reads
/// the `TextureDetail` setting when it starts.
pub fn character_skin_at(
    texture_detail: u32,
    game: &GameData,
    model_name: &str,
    record: &CharacterRecord,
    look_word: u32,
    physique: &exa_formats::morph::Physique,
    seed: u32,
) -> (SkinLook, Option<exa_assets::SkinCompositeJob>) {
    let lower = model_name.to_ascii_lowercase();
    let stem = lower.strip_suffix("base.rfc").unwrap_or(&lower).to_string();
    let weights = exa_character::texture_job::skin_weights(physique);
    let mut state = seed;
    let mut fresh = || {
        state = exa_character::look::random_step(state);
        state
    };
    let exists = |name: &str| game.texture(name).is_some();
    let job = exa_character::texture_job::SkinJob::of_record(
        texture_detail,
        &stem,
        record,
        look_word,
        &weights,
        &mut fresh,
        &exists,
    );
    let set = exa_character::look::skin_set(look_word, record.female);
    (
        SkinLook {
            stem,
            tone: record.skin,
            female: set == exa_character::look::SkinSet::Female,
            textures: set != exa_character::look::SkinSet::None,
        },
        job.composite_job(),
    )
}

/// The texture-only rebuild of a built body's skin
/// ([`exa_character::rebuild::retexture_only`]): the skin job built again
/// from `record`, which takes the first apparel texture of `apparel`, as
/// [`character_skin`] gives it.
pub fn character_retexture(
    game: &GameData,
    model_name: &str,
    record: &CharacterRecord,
    look_word: u32,
    physique: &exa_formats::morph::Physique,
    seed: u32,
    apparel: &[Option<String>],
) -> (SkinLook, Option<exa_assets::SkinCompositeJob>) {
    let lower = model_name.to_ascii_lowercase();
    let stem = lower.strip_suffix("base.rfc").unwrap_or(&lower).to_string();
    let weights = exa_character::texture_job::skin_weights(physique);
    let mut state = seed;
    let mut fresh = || {
        state = exa_character::look::random_step(state);
        state
    };
    let exists = |name: &str| game.texture(name).is_some();
    let job = exa_character::rebuild::retexture_only(
        exa_character::factory::PIXEL_FORMAT,
        &stem,
        record,
        look_word,
        &weights,
        &mut fresh,
        &exists,
        apparel,
    );
    let set = exa_character::look::skin_set(look_word, record.female);
    (
        SkinLook {
            stem,
            tone: record.skin,
            female: set == exa_character::look::SkinSet::Female,
            textures: set != exa_character::look::SkinSet::None,
        },
        job.composite_job(),
    )
}

/// Races with the human frame (human, skeleton, ancient): their bodies take
/// the skeleton's physical links. Whether a race is dressed is its look
/// word's ([`exa_formats::races::Race::wears_apparel`]), not the frame.
pub fn human_frame(race: u8) -> bool {
    race <= 2
}

/// The demon's race byte: its model carries 27 bone nodes, nine more than
/// the template body's eighteen (its tail and wings, with body chunks of
/// their own).
pub const DEMON: u8 = 11;

/// Races Exarust builds a physical body for: every race.
///
/// The original builds every character's body with one builder, whatever
/// its race: the race model's parts, each numbered node the skeleton has a
/// bone for taking the one template body that ships (`humanoid.rsq`'s
/// eighteen bones with their links, thorax pins and foot contacts), then
/// the character init, whose race branches only re-tune that body
/// ([`character_muscles`], [`body_stats`]). A node the skeleton has no
/// bone for keeps its model's own body chunk as a plain rigid body hung
/// from its parent (the demon's tail and wings,
/// [`crate::limp::own_part_body`]). The wraith's model has only the twelve
/// upper parts (its race hovers, so its feet routine holds it up with no
/// legs). Only the human frame wears apparel ([`human_frame`]).
pub fn physical_frame(race: u8) -> bool {
    let _ = race;
    true
}

/// The factors a race gives its bodies' muscles.
pub fn race_muscles(body: &RaceBody) -> RaceMuscles {
    RaceMuscles {
        stance: body.stance,
        arm_relaxation: body.arm_relaxation,
        balance_bonus: body.balance_bonus,
        damping_ratio: body.damping_ratio,
        clip_rate: body.clip_rate,
        gaits: exa_physics::race_runtime::rows_of(body),
        golem: false,
        hovers: false,
        chest_pins: 1.0,
    }
}

/// The factors a character's race gives its body's muscles, with the
/// character init's race presets over the race record's balance bonus and
/// arm relaxation (the Fael, the ghouls, the gobbler and the golems; a
/// human keeps its record's).
pub fn character_muscles(
    body: &RaceBody,
    stats: &exa_formats::character_stats::CharacterStats,
) -> RaceMuscles {
    RaceMuscles {
        balance_bonus: stats.balance_bonus,
        arm_relaxation: stats.arm_relaxation,
        golem: stats.golem,
        chest_pins: stats.chest_pin_scale,
        ..race_muscles(body)
    }
}

/// What a character's stats give its body.
pub fn body_stats(stats: &exa_formats::character_stats::CharacterStats) -> BodyStats {
    BodyStats {
        max_energy: stats.max_energy,
        scale: stats.scale,
        head_gain: stats.head_gain,
        head_factor: stats.head_factor,
        walking_arms: stats.walking_arms,
        pin_factor: stats.pin_factor,
        size: stats.size,
        feral: stats.feral,
        encumbrance: stats.encumbrance,
    }
}

/// A scene body command: what the game asks the generator to do.
#[derive(Message, Clone, Debug, PartialEq)]
pub enum SceneCommand {
    /// Build a body from the plan.
    Spawn(Box<SceneBodyPlan>),
    /// Remove a body, capsule and subtree.
    Despawn(Entity),
    /// Reset a body the match keeps for its next round and stand it at
    /// its round place ([`crate::match_layout::KeptReset`];
    /// [`reset_kept_bodies`]).
    Reset {
        body: Entity,
        reset: crate::match_layout::KeptReset,
        place: Place,
    },
}

/// A body was built, with the plan that built it.
#[derive(Message, Clone, Debug, PartialEq)]
pub struct SceneBodyBuilt {
    pub plan: Box<SceneBodyPlan>,
    pub body: SpawnedBody,
}

/// The actor templates and jitter, kept across spawns.
#[derive(Resource, Default)]
pub struct SceneActors {
    pub cache: crate::prelude::ActorCache,
    pub roll: u32,
    /// The profession grid's drift, shared across the process's spawns.
    pub professions: ProfessionCatalog,
    /// The last variant index a random NPC drew.
    pub previous_variant: u32,
}

/// Runs the scene body generator.
///
/// It sits in `Update`, so its commands apply before the frame's body
/// draw. Without the game's packs
/// (`Game`) it drops its commands, which lets a test app schedule the
/// generator without an installation.
pub struct SceneBodiesPlugin;

impl Plugin for SceneBodiesPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<SceneCommand>()
            .add_message::<SceneBodyBuilt>()
            .init_resource::<SceneActors>()
            .add_systems(
                Update,
                (apply_scene_commands, reset_kept_bodies).in_set(exa_physics::FramePhase::Session),
            );
    }
}

/// The motion a kept body starts for its next round (the original's
/// clip 3), with no blend and no lead-in from the pose it held.
pub const KEPT_MOTION: u32 = 3;

/// A body the next round keeps, reset as the original's kept-body reset
/// does: yellow health takes red, the shield arm is full, the condition is
/// 0, and its scene marker takes the standby behaviour and, for a
/// non-player, the AI's held clocks and no combat target. Its
/// motion restarts at [`KEPT_MOTION`] with no blend and no capture (the
/// original's current motion word −1 and capture key −1 around the start),
/// and the body is put living at its round place
/// ([`crate::limp::LivingPlacement`]): the pelvis at the freshly sampled
/// pose's stand height (the original writes that word as the frame's
/// height, over the world's origin), facing the place's forward, its held
/// items put back in its hands.
#[allow(clippy::type_complexity)]
pub fn reset_kept_bodies(
    mut commands: Commands,
    mut messages: MessageReader<SceneCommand>,
    motions: Option<Res<exa_anim::Motions>>,
    mut bodies: Query<(
        &mut exa_combat::Fighter,
        &mut exa_combat::Condition,
        Option<&mut exa_combat::block::ShieldHold>,
        Option<&mut SceneFighter>,
        Option<&mut exa_anim::Animator>,
        Option<&mut exa_ai::combatant::Combatant>,
    )>,
) {
    for command in messages.read() {
        let SceneCommand::Reset { body, reset, place } = command else {
            continue;
        };
        let Ok((mut fighter, mut condition, hold, marker, animator, combatant)) =
            bodies.get_mut(*body)
        else {
            continue;
        };
        fighter.health.yellow = fighter.health.red;
        if let exa_combat::damage::Guard::Shield(guard) = &mut fighter.guard {
            guard.stamina = 1.0;
        }
        if let Some(mut hold) = hold {
            hold.guard.stamina = 1.0;
        }
        *condition = exa_combat::Condition::NORMAL;
        if let Some(mut marker) = marker {
            marker.behaviour = Some(reset.behaviour);
            if let Some(act_at) = reset.jitter_at_ms {
                marker.act_at_ms = act_at;
            }
        }
        // A non-player (the one with the AI's clocks) forgets its combat
        // target too.
        if reset.act_at_ms.is_some()
            && let Some(mut combatant) = combatant
        {
            combatant.target = None;
        }
        if let (Some(mut anim), Some(motions)) = (animator, motions.as_deref()) {
            motions.start_requested(&mut anim, KEPT_MOTION);
            anim.pending = None;
            anim.leading = false;
            anim.capture = None;
        }
        let at = Vec3::new(place.position[0], 0.0, place.position[2]) / 100.0;
        let yaw = place.forward[0].atan2(place.forward[2]);
        commands
            .entity(*body)
            .insert(crate::limp::LivingPlacement::at(
                at,
                yaw,
                crate::limp::FrameHeight::Stand,
            ));
        info!(
            "scene body {body:?}: kept for the next round, reset and placed at ({:.0}, {:.0}) cm facing {:.1} deg",
            place.position[0],
            place.position[2],
            yaw.to_degrees()
        );
    }
}

#[allow(clippy::too_many_arguments)]
pub fn apply_scene_commands(
    mut commands: Commands,
    game: Option<Res<Game>>,
    clock: Option<Res<crate::effects::EffectClock>>,
    mut actors: ResMut<SceneActors>,
    mut cache: ResMut<ModelCache>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<exa_render::material::ExaMaterial>>,
    mut images: ResMut<Assets<Image>>,
    support: Option<Res<bevy::image::CompressedImageFormatSupport>>,
    players: Query<Entity, With<crate::player::Player>>,
    bodies: Query<Entity>,
    models: Query<&ChildOf, With<SceneFighter>>,
    mut tables: Local<Option<GameTables>>,
    frame_physics: Option<Res<exa_physics::collision_share::FramePhysics>>,
    mut messages: MessageReader<SceneCommand>,
    mut built: MessageWriter<SceneBodyBuilt>,
) {
    // Most frames ask for nothing: the game's tables are only read (once)
    // when a command comes.
    if messages.is_empty() {
        return;
    }
    let Some(game) = game else {
        messages.clear();
        return;
    };
    if tables.is_none() {
        *tables = game_items(&game).map(|items| {
            let facts: std::collections::BTreeMap<u32, ItemFacts> = items
                .iter()
                .map(|item| (item.id, ItemFacts::of_item(item)))
                .collect();
            GameTables {
                outfits: OutfitTables::build(|id| facts.get(&id.0).cloned()),
                items,
                races: game_races(&game),
                book: game_roles(&game),
            }
        });
    }
    let Some(GameTables {
        items,
        races,
        book,
        outfits,
    }) = tables.as_ref()
    else {
        messages.clear();
        return;
    };
    // A spectated arena match has no player body (`crate::spectate`): its
    // fighters' duel target starts as no entity, and their brains pick
    // their foes as they do among themselves.
    let player = players.iter().next().unwrap_or(Entity::PLACEHOLDER);
    for command in messages.read() {
        match command {
            SceneCommand::Spawn(plan) => {
                let mut loader = ModelLoader {
                    game: &game.0,
                    cache: &mut cache,
                    meshes: &mut meshes,
                    materials: &mut materials,
                    images: &mut images,
                    bc_supported: model::bc_supported(support.as_deref()),
                };
                let SceneActors {
                    cache,
                    roll,
                    professions,
                    previous_variant,
                } = &mut *actors;
                let mut context = SpawnContext {
                    game: &game,
                    loader: &mut loader,
                    items,
                    outfits,
                    professions,
                    previous_variant,
                    races,
                    actors: cache,
                    book,
                    player,
                    now_ms: clock.as_ref().map_or(0, |clock| clock.now_ms),
                    roll,
                    clock_seed,
                };
                // The arena spawners stand the body on the floor the line
                // cast meets, 5 cm over it.
                let snapped = plan
                    .snap
                    .then(|| {
                        let physics = frame_physics.as_deref()?;
                        let at = exa_world::start::arena_snap(plan.at, |from, dir, reach| {
                            physics.0.line_cast(from, dir, reach)
                        });
                        info!("arena snap: a body planned at {} stands at {at:?}", plan.at);
                        at
                    })
                    .flatten()
                    .map(|at| SceneBodyPlan {
                        at,
                        ..(**plan).clone()
                    });
                let plan = snapped.as_ref().unwrap_or(plan);
                if let Some(body) = spawn_scene_body(&mut commands, &mut context, plan) {
                    built.write(SceneBodyBuilt {
                        plan: Box::new(plan.clone()),
                        body,
                    });
                }
            }
            SceneCommand::Despawn(entity) => {
                // A body is named by its root or by its body model (the
                // entity the match's queries see); a model's root goes with
                // it.
                let root = models.get(*entity).map_or(*entity, ChildOf::parent);
                if bodies.get(root).is_ok() {
                    commands.entity(root).despawn();
                }
            }
            // A kept body's reset runs in its own system.
            SceneCommand::Reset { .. } => {}
        }
    }
}

/// The game's tables a spawn reads, parsed once per process.
pub struct GameTables {
    items: Vec<Item>,
    races: Vec<Race>,
    book: exa_formats::roles::RoleDb,
    outfits: OutfitTables,
}

/// The game's object database as items.
fn game_items(game: &Game) -> Option<Vec<Item>> {
    let bytes = game.0.pack(PackKind::Resource)?.get("objdb.rdb")?;
    let database = exa_formats::rdb::Database::parse(bytes).ok()?;
    Some(exa_formats::objdb::items(&database))
}

/// The game's race table.
pub(crate) fn game_races(game: &Game) -> Vec<Race> {
    game.0
        .pack(PackKind::Resource)
        .and_then(|pack| pack.get("races.rdb"))
        .and_then(|bytes| exa_formats::races::parse(bytes).ok())
        .unwrap_or_default()
}

/// The game's role database.
fn game_roles(game: &Game) -> exa_formats::roles::RoleDb {
    game.0
        .pack(PackKind::Resource)
        .and_then(|pack| pack.get("charroles.rdb"))
        .and_then(|bytes| exa_formats::roles::RoleDb::parse(bytes).ok())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::arena_spawn::{
        DEGREE, generic_plan, hire_plan, shopkeeper_plan, specialist_plan, yaw_radians,
    };
    use crate::match_layout::{Place, opponent_place};
    use exa_formats::characters::CharacterRecord;

    /// A golem keeps its race record's stance factor, damping ratio, clip
    /// rate and pin factor. The character init's golem branch writes 0.75,
    /// 0.95, 1 and 1 into them, but the race join that every race branch
    /// reaches afterwards writes the record's stance, damping ratio and
    /// clip rate again, and the feral step writes its pin factor; only the
    /// branch's arm relaxation (0.5, the boss's none) and its golem suit
    /// survive. The shipped golems store a stance of 1.
    #[test]
    fn a_golem_keeps_its_race_records_stance() {
        let record = RaceBody {
            stance: 1.0,
            damping_ratio: 0.95,
            ..RaceBody::FALLBACK
        };
        let stats = exa_formats::character_stats::CharacterStats {
            golem: true,
            arm_relaxation: 0.5,
            ..Default::default()
        };
        let muscles = character_muscles(&record, &stats);
        assert_eq!(muscles.stance, 1.0);
        assert_eq!(muscles.damping_ratio, 0.95);
        assert_eq!(muscles.arm_relaxation, 0.5);
        let body = exa_physics::body::Ragdoll::new(&[])
            .with_drive()
            .with_race(muscles);
        let drive = body.drive.unwrap();
        assert_eq!(drive.stance(), 1.0);
        assert!(drive.golem_powered);
    }

    /// A kept body's reset, through the scene system: yellow takes red,
    /// the shield arm fills, the condition is 0 and the marker takes the
    /// standby behaviour and the held clock.
    #[test]
    fn a_kept_body_is_reset_for_the_next_round() {
        let mut app = App::new();
        app.add_message::<SceneCommand>()
            .add_systems(Update, reset_kept_bodies);
        let mut fighter = exa_combat::Fighter::default();
        fighter.health.yellow = 0.05;
        fighter.health.red = 0.2;
        fighter.guard = exa_combat::damage::Guard::Shield(exa_combat::damage::ShieldGuard {
            stamina: 0.25,
            ..Default::default()
        });
        let body = app
            .world_mut()
            .spawn((
                fighter,
                exa_combat::Condition(0x300),
                SceneFighter {
                    team: 2,
                    company: false,
                    id: 0,
                    damage: 0.0,
                    condition_health: 0.0,
                    act_at_ms: 0,
                    behaviour: None,
                },
            ))
            .id();
        let mut roll = 1;
        let reset = crate::match_layout::reset_kept(false, 5_000, &mut roll);
        app.world_mut().write_message(SceneCommand::Reset {
            body,
            reset,
            place: opponent_place([900.0, 0.0, 100.0]),
        });
        app.update();
        let fighter = app.world().get::<exa_combat::Fighter>(body).unwrap();
        assert_eq!(fighter.health.yellow, 0.2);
        let exa_combat::damage::Guard::Shield(guard) = fighter.guard else {
            panic!("the guard stays a shield");
        };
        assert_eq!(guard.stamina, 1.0);
        assert_eq!(
            *app.world().get::<exa_combat::Condition>(body).unwrap(),
            exa_combat::Condition::NORMAL
        );
        let marker = app.world().get::<SceneFighter>(body).unwrap();
        assert_eq!(
            marker.behaviour,
            Some(crate::match_layout::STANDBY_BEHAVIOUR)
        );
        // The roll stepped once: 0x08088406, whose high share of 10000 is 313.
        assert_eq!(roll, 0x0808_8406);
        assert_eq!(marker.act_at_ms, 5_000 + 10_000 + 313);
    }

    /// The kept-body reset, run by its live system with the limp plugin's
    /// placement in the fixed step after it: the body restarts the kept
    /// motion with no capture, stands living at its round place (the
    /// fixture's footless pose has a stand height of 0, so its pelvis sits
    /// on the world's origin height), faces the place's forward, forgets
    /// its combat target and is asked to put its held items back.
    #[test]
    fn a_kept_body_is_put_living_at_its_round_place() {
        let mut app = crate::limp::tests::placement_app();
        app.insert_resource(crate::limp::tests::motions_named(&[
            "Idle", "Walk", "Run", "Kept",
        ]))
        .add_message::<SceneCommand>()
        .add_systems(Update, reset_kept_bodies);
        let world = app.world_mut();
        let character = world
            .spawn((
                Transform::from_translation(Vec3::new(4.0, 0.0, -3.0)),
                exa_physics::CharacterBody::default(),
            ))
            .id();
        let body = crate::limp::tests::spawn_body(world, character);
        let combatant = exa_ai::combatant::Combatant {
            target: Some(character),
            ..Default::default()
        };
        world.entity_mut(body).insert((
            exa_combat::Fighter::default(),
            exa_combat::Condition(0x300),
            combatant,
        ));
        app.update();
        let place = Place {
            position: [300.0, 5.0, -200.0],
            forward: [0.0, 0.0, -1.0],
        };
        let mut roll = 1;
        let reset = crate::match_layout::reset_kept(false, 5_000, &mut roll);
        app.world_mut()
            .write_message(SceneCommand::Reset { body, reset, place });
        app.update();
        {
            let anim = app.world().get::<exa_anim::Animator>(body).unwrap();
            assert_eq!(anim.action, "Kept");
        }
        // The next update's fixed step places it.
        app.update();
        let world = app.world();
        let ragdoll = world.get::<exa_physics::body::Ragdoll>(body).unwrap();
        let pelvis = Vec3::from(ragdoll.parts[0].transform().translation);
        assert!(
            (pelvis.with_y(0.0) - Vec3::new(3.0, 0.0, -2.0)).length() < 1e-3
                && pelvis.y.abs() < 0.02,
            "{pelvis:?}"
        );
        let root = world.get::<Transform>(character).unwrap().translation;
        assert!(
            (root - Vec3::new(3.0, 0.0, -2.0)).length() < 0.02,
            "{root:?}"
        );
        let turn = world.get::<Transform>(body).unwrap().rotation;
        assert!(
            turn.angle_between(Quat::from_rotation_y(std::f32::consts::PI)) < 1e-4,
            "{turn:?}"
        );
        let combatant = world.get::<exa_ai::combatant::Combatant>(body).unwrap();
        assert_eq!(combatant.target, None);
        assert!(
            !world
                .entity(body)
                .contains::<crate::limp::LivingPlacement>()
        );
        assert_eq!(
            *world.get::<exa_combat::Condition>(body).unwrap(),
            exa_combat::Condition::NORMAL
        );
    }

    fn place() -> Place {
        opponent_place([900.0, 0.0, 100.0])
    }

    #[test]
    fn a_generated_opponent_takes_its_team_role_and_words() {
        let plan = opponent_plan(generic_plan(3, 2), &place(), 0x12, 1_000, 3_000);
        assert_eq!(plan.team, 2);
        assert_eq!(plan.roles, vec![0x12]);
        assert!(plan.clear_roles);
        assert_eq!(plan.damage, -100.0);
        assert_eq!(plan.condition_health, 100.0);
        assert_eq!(plan.act_at_ms, 4_000);
        assert_eq!(plan.behaviour, Some(OPPONENT_BEHAVIOUR));
        assert_eq!(plan.at, Vec3::new(9.0, 0.05, -1.0));
        assert!(plan.yaw.abs() < 1e-6);
        assert_eq!(plan.actor(), None);
        let BodyLook::Generated(fighter) = plan.look else {
            panic!("a generic opponent takes a generated record");
        };
        assert_eq!(fighter.level, 3);
        assert_eq!(
            fighter.outfit,
            crate::arena_records::OutfitSource::Level {
                level: 2,
                warmth: (3.0f64 * 0.05) as f32,
                mode_flags: 0
            }
        );
    }

    #[test]
    fn a_hire_opponent_keeps_its_drawn_weapon_and_the_profile_level() {
        let plan = hire_opponent_plan(hire_plan(4, 0, 5), &place(), 0x12, Some(0x1234), 0, 0);
        assert_eq!(plan.weapon, Some(0x1234));
        assert_eq!(plan.id, 7);
        assert_eq!(plan.act_at_ms, 0);
        let unarmed = hire_opponent_plan(hire_plan(4, 0, 0), &place(), 0x12, None, 0, 0);
        assert_eq!(unarmed.weapon, None);
        let BodyLook::Generated(fighter) = unarmed.look else {
            panic!("a hire opponent takes a generated record");
        };
        assert_eq!(
            fighter.outfit,
            crate::arena_records::OutfitSource::Profile(hire_plan(4, 0, 0).outfit)
        );
    }

    #[test]
    fn the_beast_takes_its_item_id_and_role() {
        let plan = beast_scene_plan(3, &place(), 100, 3_000);
        assert_eq!(plan.look, BodyLook::Beast(3));
        assert_eq!(plan.actor(), None);
        assert_eq!(plan.team, 2);
        assert_eq!(plan.roles, vec![0x12]);
        assert_eq!(plan.id, 0x1f6);
        assert_eq!(plan.act_at_ms, 3_100);
    }

    #[test]
    fn a_row_armed_hire_draws_its_weapon_in_the_record() {
        let plan = hire_row_plan(hire_plan(4, 0, 2), &place(), 0x12, [5, 6, 0], 0, 0);
        assert_eq!(plan.weapon, None);
        let BodyLook::Generated(fighter) = plan.look else {
            panic!("a hire opponent takes a generated record");
        };
        assert_eq!(fighter.weapon_row, Some([5, 6, 0]));
        assert_eq!(fighter.weapon, None);
    }

    #[test]
    fn a_company_entrant_is_the_players_side_with_its_saved_health() {
        let plan = company_plan(Some(("Ash", 32_768)), None, &place(), 0x11, 3, 0, 3_000);
        assert_eq!(plan.team, 1);
        assert_eq!(plan.roles, vec![0x11]);
        assert_eq!(plan.name.as_deref(), Some("Ash"));
        assert!((plan.health - 0.5).abs() < 1e-4);
        assert!(matches!(plan.brain, BodyBrain::Npc));
        assert_eq!(plan.damage, 100.0);
        // The word is kept for the spawn, which takes the double product:
        // a maximum of 0.3 and the word 259 give 0x3a9b6702, where the
        // single share times the maximum gives 0x3a9b6703.
        assert_eq!(plan.health_word, Some(32_768));
        let low = company_plan(Some(("Bo", 259)), None, &place(), 0x11, 3, 0, 3_000);
        assert_eq!(low.start_health(0.3).to_bits(), 0x3a9b_6702);
        assert_eq!((0.3 * low.health).to_bits(), 0x3a9b_6703);
        let empty = company_plan(None, None, &place(), 0x11, 1, 0, 3_000);
        assert_eq!(empty.health, 1.0);
        assert_eq!(empty.start_health(0.25), 0.25);
        assert_eq!(empty.name, None);
    }

    #[test]
    fn the_hub_places_the_shopkeeper_and_a_specialist_at_their_spots() {
        let shop = hub_body_plan(&shopkeeper_plan(), true);
        assert_eq!(shop.at, Vec3::new(-3.2, 0.0, -1.1));
        assert_eq!(shop.yaw.to_bits(), (15.0f32 * DEGREE).to_bits());
        assert_eq!(shop.roles, vec![0x11, 0x21]);
        assert!(!shop.clear_roles);
        assert_eq!(shop.actor(), Some(SHOPKEEPER_TEMPLATE));
        let physician = specialist_plan([-2700.0, 0.0, 1250.0], 140.0);
        let plan = hub_body_plan(&physician, false);
        assert_eq!(plan.at, Vec3::new(-27.0, 0.0, 12.5));
        assert_eq!(plan.yaw.to_bits(), yaw_radians(140.0).to_bits());
        assert_eq!(plan.roles, vec![0x11, 0x21]);
        assert_eq!(plan.actor(), Some(fighter_template(0, 0)));
        assert_eq!(plan.damage, -100.0);
    }

    /// Every race is physical: the human frame (bytes 0–2), the ogre (3),
    /// Sir (4), the Fael (5), the ghouls (6, 7), the gobbler (8), the
    /// manipulator (9), the harvester (10), the demon (11), the hovering
    /// wraith (14) and the golems (16–20).
    #[test]
    fn every_race_takes_a_physical_body() {
        for race in [
            0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, DEMON, 14, 16, 17, 18, 19, 20,
        ] {
            assert!(physical_frame(race), "{race}");
        }
        assert!(!human_frame(16));
        assert!(!human_frame(6));
    }

    #[test]
    fn the_fighter_template_is_bounded_by_level_and_tier() {
        assert_eq!(fighter_template(0, 0), "opponent01");
        assert_eq!(fighter_template(5, 5), FIGHTER_TEMPLATES[15]);
        assert_eq!(fighter_template(-3, -7), "opponent01");
        assert_eq!(fighter_template(99, 99), FIGHTER_TEMPLATES[15]);
    }

    #[test]
    fn a_record_plan_carries_its_own_record() {
        let record = CharacterRecord {
            name: "Named".into(),
            ..CharacterRecord::default()
        };
        let plan = SceneBodyPlan {
            look: BodyLook::Record(Box::new(record.clone())),
            name: Some("Shown".into()),
            ..SceneBodyPlan::base(&place())
        };
        assert_eq!(plan.actor(), None);
        assert_eq!(plan.name.as_deref(), Some("Shown"));
        assert!(matches!(plan.look, BodyLook::Record(_)));
    }

    /// A saved record's pools replace the plan's full health. Empty pools
    /// leave the body empty; a full record leaves the plan's full health.
    #[test]
    fn a_saved_record_spawns_at_its_health_pools() {
        let mut wounded = CharacterRecord::default();
        wounded.pools.yellow = 0;
        wounded.pools.red = 0;
        let mut fighter = exa_combat::Fighter::default();
        let max = fighter.health.max;
        fighter.health.yellow = max;
        fighter.health.red = max;
        apply_saved_pools(&wounded, &mut fighter);
        assert_eq!(fighter.health.yellow, 0.0);
        assert_eq!(fighter.health.red, 0.0);

        let mut fighter = exa_combat::Fighter::default();
        fighter.health.yellow = max;
        fighter.health.red = max;
        apply_saved_pools(&CharacterRecord::default(), &mut fighter);
        assert!((fighter.health.yellow - max).abs() < 1e-3);
        assert!((fighter.health.red - max).abs() < 1e-3);
    }

    /// The installed game's body for an opponent is built with the merged
    /// body model, its ragdoll, its fighter, its duellist and the scene
    /// marker; skipped without `EXANIMA_DIR`.
    #[test]
    fn a_real_opponent_body_is_built_from_its_plan() {
        let Some(mut world) = real_world() else {
            return;
        };
        let game = world.remove_resource::<Game>().unwrap();
        let mut cache = world.remove_resource::<ModelCache>().unwrap();
        let mut meshes = world.remove_resource::<Assets<Mesh>>().unwrap();
        let mut materials = world
            .remove_resource::<Assets<exa_render::material::ExaMaterial>>()
            .unwrap();
        let mut images = world.remove_resource::<Assets<Image>>().unwrap();
        let items = game_items(&game).unwrap();
        let facts: std::collections::BTreeMap<u32, ItemFacts> = items
            .iter()
            .map(|item| (item.id, ItemFacts::of_item(item)))
            .collect();
        let outfits = OutfitTables::build(|id| facts.get(&id.0).cloned());
        let races = game_races(&game);
        let book = game_roles(&game);
        let mut actors = crate::prelude::ActorCache::new();
        let mut professions = ProfessionCatalog::default();
        let mut previous_variant = 0;
        let mut roll = 0u32;
        let player = world.spawn(()).id();
        let mut plan = opponent_plan(generic_plan(3, 2), &place(), 0x12, 0, 3_000);
        plan.at = Vec3::new(0.0, 0.0, 0.0);
        let mut loader = ModelLoader {
            game: &game.0,
            cache: &mut cache,
            meshes: &mut meshes,
            materials: &mut materials,
            images: &mut images,
            bc_supported: false,
        };
        let mut commands = world.commands();
        let spawned = {
            let mut context = SpawnContext {
                game: &game,
                loader: &mut loader,
                items: &items,
                outfits: &outfits,
                professions: &mut professions,
                previous_variant: &mut previous_variant,
                races: &races,
                actors: &mut actors,
                book: &book,
                player,
                now_ms: 0,
                roll: &mut roll,
                clock_seed: || 0x1234_5678,
            };
            spawn_scene_body(&mut commands, &mut context, &plan)
        }
        .expect("the actor template's body");
        world.flush();
        assert!(
            world
                .get::<exa_physics::body::Physical>(spawned.model)
                .is_some()
        );
        assert!(
            world
                .get::<exa_physics::body::Ragdoll>(spawned.model)
                .is_none()
        );
        assert!(world.get::<exa_combat::Fighter>(spawned.model).is_some());
        assert!(world.get::<exa_ai::Duellist>(spawned.model).is_some());
        let marker = world.get::<SceneFighter>(spawned.model).unwrap();
        assert_eq!(marker.team, 2);
        assert!(!marker.company);
        assert_eq!(marker.act_at_ms, 3_000);
        assert!(world.get::<exa_character::Outfit>(spawned.model).is_some());
        assert!(
            world
                .get::<exa_character::record::CharacterData>(spawned.model)
                .is_some()
        );
        // The model is a child of the root and the root carries the capsule.
        assert_eq!(
            world
                .get::<ChildOf>(spawned.model)
                .map(|child| child.parent()),
            Some(spawned.root)
        );
        assert!(
            world
                .get::<exa_physics::CharacterBody>(spawned.root)
                .is_some()
        );
        assert!(world.get::<Name>(spawned.root).is_some());
        // The root's subtree goes with it (the ragdoll parts are children of
        // the model, not the root: the body model keeps its parts).
        assert!(world.get_entity(spawned.model).is_ok());
    }

    /// The generator system builds a body from a command in a running app,
    /// with the game's packs; skipped without `EXANIMA_DIR`.
    #[test]
    fn the_generator_system_stands_a_body_from_a_command() {
        let Some(mut app) = real_app() else {
            return;
        };
        app.add_plugins((exa_physics::PhysicsPlugin, SceneBodiesPlugin));
        app.world_mut()
            .spawn((crate::player::Player, Transform::default()));
        let plan = opponent_plan(generic_plan(2, 1), &place(), 0x12, 0, 3_000);
        app.world_mut()
            .write_message(SceneCommand::Spawn(Box::new(plan)));
        for _ in 0..3 {
            app.update();
        }
        let built: Vec<SceneBodyBuilt> = app
            .world_mut()
            .resource_mut::<Messages<SceneBodyBuilt>>()
            .drain()
            .collect();
        assert_eq!(built.len(), 1);
        assert!(
            app.world()
                .get::<exa_physics::body::Physical>(built[0].body.model)
                .is_some()
        );
        // The character stands on the root, with nothing in the rapier
        // world.
        assert!(
            app.world()
                .get::<exa_physics::CharacterBody>(built[0].body.root)
                .is_some()
        );
        assert_eq!(
            app.world()
                .resource::<exa_physics::Physics>()
                .0
                .bodies
                .len(),
            0
        );
        // A despawn by the body model (what the match's queries see)
        // removes the root and the body with it.
        app.world_mut()
            .write_message(SceneCommand::Despawn(built[0].body.model));
        app.update();
        assert!(app.world().get_entity(built[0].body.root).is_err());
        assert!(app.world().get_entity(built[0].body.model).is_err());
    }

    #[test]
    fn a_practice_partner_stands_at_the_fixed_place() {
        let plan = practice_partner_plan("opponent01", 1_000);
        assert_eq!(plan.actor(), Some("opponent01"));
        assert_eq!(plan.at, Vec3::new(0.0, 0.05, 1.07));
        assert_eq!(plan.yaw, 0.0);
        assert_eq!(plan.roles, vec![0x10]);
        assert_eq!(plan.act_at_ms, 4_000);
        assert_eq!(plan.name.as_deref(), Some("opponent01"));
        assert!(plan.practice);
        // The second and third traits are the ones the brain reads: confidence
        // 1 and restraint −1. The fourth trait is not part of the write.
        let written = crate::prelude::practice_opponent(CharacterRecord::default());
        assert_eq!(written.record.traits[3], 0.0);
        let mut roll = 0;
        let mind =
            exa_ai::personality::personality(0.0, written.record.traits, 0.0, false, &mut roll);
        assert_eq!((mind.confidence, mind.restraint), (1.0, -1.0));
    }

    /// An actor template wears the items of its own database. opponent01's
    /// worn ids 2, 3 and 4 are its trousers, shirt and sandals, not the game's
    /// gloves, helm and boots. Skipped without an installation.
    #[test]
    fn an_actor_template_wears_its_own_items() {
        let Some(mut world) = real_world() else {
            return;
        };
        let game = world.remove_resource::<Game>().unwrap();
        let mut cache = world.remove_resource::<ModelCache>().unwrap();
        let mut meshes = world.remove_resource::<Assets<Mesh>>().unwrap();
        let mut materials = world
            .remove_resource::<Assets<exa_render::material::ExaMaterial>>()
            .unwrap();
        let mut images = world.remove_resource::<Assets<Image>>().unwrap();
        let items = game_items(&game).unwrap();
        let facts: std::collections::BTreeMap<u32, ItemFacts> = items
            .iter()
            .map(|item| (item.id, ItemFacts::of_item(item)))
            .collect();
        let outfits = OutfitTables::build(|id| facts.get(&id.0).cloned());
        let races = game_races(&game);
        let book = game_roles(&game);
        let mut actors = crate::prelude::ActorCache::new();
        let mut professions = ProfessionCatalog::default();
        let mut previous_variant = 0;
        let mut roll = 0u32;
        let player = world.spawn(()).id();
        let mut plan = opponent_plan(generic_plan(1, 0), &place(), 0x12, 0, 0);
        plan.look = BodyLook::Actor("opponent01".to_string());
        plan.weapon = None;
        let mut loader = ModelLoader {
            game: &game.0,
            cache: &mut cache,
            meshes: &mut meshes,
            materials: &mut materials,
            images: &mut images,
            bc_supported: false,
        };
        let mut commands = world.commands();
        let spawned = {
            let mut context = SpawnContext {
                game: &game,
                loader: &mut loader,
                items: &items,
                outfits: &outfits,
                professions: &mut professions,
                previous_variant: &mut previous_variant,
                races: &races,
                actors: &mut actors,
                book: &book,
                player,
                now_ms: 0,
                roll: &mut roll,
                clock_seed: || 1,
            };
            spawn_scene_body(&mut commands, &mut context, &plan)
        }
        .expect("opponent01's body");
        world.flush();
        let outfit = world
            .get::<exa_character::Outfit>(spawned.model)
            .expect("outfit");
        let models: Vec<&str> = outfit
            .0
            .iter()
            .map(|garment| garment.model.as_str())
            .collect();
        assert_eq!(models, ["Trouser_A", "Shirty_A", "Sandals_B"]);
        let own = world
            .get::<crate::save_kit::OwnDatabase>(spawned.model)
            .expect("the template's own database");
        assert!(own.0.base.find_index(2).is_some());
        assert!(own.0.base.find_index(3).is_some());
        assert!(own.0.base.find_index(4).is_some());
    }

    /// A practice partner's record keeps the template's fourth trait and the
    /// duellist fights with the three the spawn writes. Skipped without an
    /// installation.
    #[test]
    fn a_practice_partner_fights_with_the_written_traits() {
        let Some(mut world) = real_world() else {
            return;
        };
        let game = world.remove_resource::<Game>().unwrap();
        let mut cache = world.remove_resource::<ModelCache>().unwrap();
        let mut meshes = world.remove_resource::<Assets<Mesh>>().unwrap();
        let mut materials = world
            .remove_resource::<Assets<exa_render::material::ExaMaterial>>()
            .unwrap();
        let mut images = world.remove_resource::<Assets<Image>>().unwrap();
        let items = game_items(&game).unwrap();
        let facts: std::collections::BTreeMap<u32, ItemFacts> = items
            .iter()
            .map(|item| (item.id, ItemFacts::of_item(item)))
            .collect();
        let outfits = OutfitTables::build(|id| facts.get(&id.0).cloned());
        let races = game_races(&game);
        let book = game_roles(&game);
        let mut actors = crate::prelude::ActorCache::new();
        let fourth = actors
            .template(&game, "opponent01", false)
            .expect("opponent01")
            .traits[3];
        let mut professions = ProfessionCatalog::default();
        let mut previous_variant = 0;
        let mut roll = 0u32;
        let player = world.spawn(()).id();
        let plan = practice_partner_plan("opponent01", 1_000);
        let mut loader = ModelLoader {
            game: &game.0,
            cache: &mut cache,
            meshes: &mut meshes,
            materials: &mut materials,
            images: &mut images,
            bc_supported: false,
        };
        let mut commands = world.commands();
        let spawned = {
            let mut context = SpawnContext {
                game: &game,
                loader: &mut loader,
                items: &items,
                outfits: &outfits,
                professions: &mut professions,
                previous_variant: &mut previous_variant,
                races: &races,
                actors: &mut actors,
                book: &book,
                player,
                now_ms: 1_000,
                roll: &mut roll,
                clock_seed: || 1,
            };
            spawn_scene_body(&mut commands, &mut context, &plan)
        }
        .expect("the practice partner");
        world.flush();
        let data = world
            .get::<exa_character::record::CharacterData>(spawned.model)
            .expect("record");
        assert_eq!(data.traits, [-100.0, 100.0, 100.0, fourth]);
        let mind = world
            .get::<exa_ai::Duellist>(spawned.model)
            .expect("duellist")
            .personality
            .expect("personality");
        assert_eq!((mind.confidence, mind.restraint), (1.0, -1.0));
    }

    /// The skin job's side follows the texture detail it is given: 512
    /// below 3, 1024 from 3 (shipped data).
    #[test]
    fn the_skin_maps_follow_the_texture_detail() {
        let Some(dir) = exa_assets::locate_install(None) else {
            return;
        };
        let Ok(data) = exa_assets::GameData::open(&dir) else {
            return;
        };
        let record = CharacterRecord::default();
        let physique = exa_formats::morph::Physique::of_record(&record);
        let side = |detail| {
            character_skin_at(
                detail,
                &data,
                model::BODY_MODEL,
                &record,
                0x1BF,
                &physique,
                1,
            )
            .1
            .map(|job| job.side)
        };
        assert_eq!(side(2), Some(512));
        assert_eq!(side(3), Some(1024));
        assert_eq!(side(5), Some(1024));
    }

    /// An app with the game's packs and the asset registries, when
    /// `EXANIMA_DIR` names an installation.
    fn real_app() -> Option<App> {
        let dir = exa_assets::locate_install(None)?;
        let data = exa_assets::GameData::open(&dir).ok()?;
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, bevy::asset::AssetPlugin::default()))
            .init_asset::<Mesh>()
            .init_asset::<exa_render::material::ExaMaterial>()
            .init_asset::<Image>()
            .init_resource::<ModelCache>()
            .insert_resource(Game(std::sync::Arc::new(data)));
        Some(app)
    }

    /// A world with the game's packs and the asset registries, when
    /// `EXANIMA_DIR` names an installation.
    fn real_world() -> Option<World> {
        let dir = exa_assets::locate_install(None)?;
        let data = exa_assets::GameData::open(&dir).ok()?;
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, bevy::asset::AssetPlugin::default()))
            .init_asset::<Mesh>()
            .init_asset::<exa_render::material::ExaMaterial>()
            .init_asset::<Image>()
            .init_resource::<ModelCache>()
            .insert_resource(Game(std::sync::Arc::new(data)));
        app.update();
        Some(std::mem::take(app.world_mut()))
    }
}
